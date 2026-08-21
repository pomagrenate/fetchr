use std::sync::Arc;
use fetchr_core::{DownloadEngine, DownloadRequest, QueueManager, RateLimiter};
use fetchr_storage::{TaskStore};
use tracing::{info, warn};

use crate::ipc::{IpcRequest, IpcResponse};

#[derive(Clone)]
pub struct DaemonService {
    queue: QueueManager,
    limiter: RateLimiter,
    engine: Arc<DownloadEngine>,
}

impl DaemonService {
    pub fn new() -> anyhow::Result<Self> {
        let store = TaskStore::open_default()?;
        let queue = QueueManager::new(store, 3);
        let limiter = RateLimiter::new(None);
        let engine = Arc::new(DownloadEngine::default());

        Ok(Self {
            queue,
            limiter,
            engine,
        })
    }

    pub fn handle_ipc(&self, req: IpcRequest) -> IpcResponse {
        match req {
            IpcRequest::AddDownload { url, output, connections } => {
                let mut download_req = DownloadRequest::new(url);
                if let Some(out) = output {
                    download_req.output_file = Some(out.into());
                }
                if let Some(conn) = connections {
                    download_req.connections = conn;
                }

                match self.queue.enqueue(&download_req) {
                    Ok(task) => {
                        info!("Enqueued new task: {} ({})", task.id, task.url);
                        IpcResponse::TaskAdded { id: task.id }
                    }
                    Err(e) => IpcResponse::Error { error: e.to_string() },
                }
            }
            IpcRequest::PauseDownload { id } => {
                match self.queue.pause(&id) {
                    Ok(_) => IpcResponse::Success { message: format!("Paused task {}", id) },
                    Err(e) => IpcResponse::Error { error: e.to_string() },
                }
            }
            IpcRequest::ResumeDownload { id } => {
                match self.queue.resume(&id) {
                    Ok(_) => IpcResponse::Success { message: format!("Resumed task {}", id) },
                    Err(e) => IpcResponse::Error { error: e.to_string() },
                }
            }
            IpcRequest::CancelDownload { id } => {
                match self.queue.cancel(&id) {
                    Ok(_) => IpcResponse::Success { message: format!("Cancelled task {}", id) },
                    Err(e) => IpcResponse::Error { error: e.to_string() },
                }
            }
            IpcRequest::ListDownloads => {
                match self.queue.list() {
                    Ok(tasks) => IpcResponse::TaskList { tasks },
                    Err(e) => IpcResponse::Error { error: e.to_string() },
                }
            }
            IpcRequest::GetStatus { id } => {
                match self.queue.store().get_task(&id) {
                    Ok(task) => IpcResponse::TaskStatus { task },
                    Err(e) => IpcResponse::Error { error: e.to_string() },
                }
            }
            IpcRequest::SetSpeedLimit { bytes_per_sec } => {
                self.limiter.set_limit(bytes_per_sec);
                let msg = match bytes_per_sec {
                    Some(limit) => format!("Speed limit set to {} bytes/sec", limit),
                    None => "Speed limit removed".to_string(),
                };
                IpcResponse::Success { message: msg }
            }
        }
    }

    /// Background worker loop polling queued tasks and running downloads.
    pub async fn run_scheduler_loop(&self) {
        info!("Starting Daemon Queue Scheduler Loop...");
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;

            if let Ok(Some(task)) = self.queue.poll_next_queued() {
                info!("Picked up queued task {} for download", task.id);
                self.queue.store().update_task_status(&task.id, "Downloading", task.downloaded_bytes).ok();

                let engine = self.engine.clone();
                let store = self.queue.store().clone();
                let task_id = task.id.clone();
                let task_url = task.url.clone();
                let target_path = task.target_path.clone();

                tokio::spawn(async move {
                    let mut req = DownloadRequest::new(task_url);
                    req.output_file = Some(target_path.into());

                    match engine.execute(req, None::<fn(_)>).await {
                        Ok(path) => {
                            info!("Task {} finished: {:?}", task_id, path);
                            let file_size = tokio::fs::metadata(&path).await.map(|m| m.len()).unwrap_or(0);
                            store.update_task_status(&task_id, "Completed", file_size).ok();
                        }
                        Err(e) => {
                            warn!("Task {} failed: {}", task_id, e);
                            store.update_task_status(&task_id, "Failed", 0).ok();
                        }
                    }
                });
            }
        }
    }
}
