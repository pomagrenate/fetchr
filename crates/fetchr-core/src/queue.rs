use std::sync::{Arc, Mutex};
use fetchr_storage::{TaskRecord, TaskStore};
use uuid::Uuid;

use crate::error::Result;
use crate::model::DownloadRequest;

#[derive(Clone)]
pub struct QueueManager {
    store: TaskStore,
    max_active_tasks: Arc<Mutex<usize>>,
}

impl QueueManager {
    pub fn new(store: TaskStore, max_active_tasks: usize) -> Self {
        Self {
            store,
            max_active_tasks: Arc::new(Mutex::new(max_active_tasks)),
        }
    }

    pub fn store(&self) -> &TaskStore {
        &self.store
    }

    pub fn set_max_active_tasks(&self, count: usize) {
        let mut guard = self.max_active_tasks.lock().unwrap();
        *guard = count;
    }

    pub fn get_max_active_tasks(&self) -> usize {
        *self.max_active_tasks.lock().unwrap()
    }

    /// Enqueues a new download request into database task registry.
    pub fn enqueue(&self, request: &DownloadRequest) -> Result<TaskRecord> {
        let id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();

        let target_path = request
            .output_file
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| request.url.clone());

        let record = TaskRecord {
            id,
            url: request.url.clone(),
            target_path,
            total_bytes: None,
            downloaded_bytes: 0,
            status: "Queued".to_string(),
            created_at: now.clone(),
            updated_at: now,
        };

        self.store.insert_task(&record)?;
        Ok(record)
    }

    pub fn pause(&self, id: &str) -> Result<()> {
        let task = self.store.get_task(id)?;
        if let Some(t) = task {
            self.store.update_task_status(id, "Paused", t.downloaded_bytes)?;
        }
        Ok(())
    }

    pub fn resume(&self, id: &str) -> Result<()> {
        let task = self.store.get_task(id)?;
        if let Some(t) = task {
            self.store.update_task_status(id, "Queued", t.downloaded_bytes)?;
        }
        Ok(())
    }

    pub fn cancel(&self, id: &str) -> Result<()> {
        self.store.delete_task(id)?;
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<TaskRecord>> {
        Ok(self.store.list_tasks()?)
    }

    /// Returns next `Queued` task to be processed if active worker slots remain.
    pub fn poll_next_queued(&self) -> Result<Option<TaskRecord>> {
        let tasks = self.store.list_tasks()?;
        let active_count = tasks
            .iter()
            .filter(|t| t.status == "Downloading")
            .count();

        let max_active = self.get_max_active_tasks();
        if active_count < max_active {
            let next = tasks.into_iter().find(|t| t.status == "Queued");
            Ok(next)
        } else {
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_queue_manager() {
        let store = TaskStore::open_in_memory().unwrap();
        let queue = QueueManager::new(store, 2);

        let req1 = DownloadRequest::new("https://example.com/file1.zip");
        let req2 = DownloadRequest::new("https://example.com/file2.zip");

        let task1 = queue.enqueue(&req1).unwrap();
        let _task2 = queue.enqueue(&req2).unwrap();

        assert_eq!(queue.list().unwrap().len(), 2);

        let next = queue.poll_next_queued().unwrap().unwrap();
        assert_eq!(next.id, task1.id);
    }
}
