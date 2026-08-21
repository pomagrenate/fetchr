use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::error::{Result, StorageError};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskRecord {
    pub id: String,
    pub url: String,
    pub target_path: String,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone)]
pub struct TaskStore {
    conn: Arc<Mutex<Connection>>,
}

impl TaskStore {
    pub fn new(conn: Connection) -> Result<Self> {
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.init_schema()?;
        Ok(store)
    }

    /// Opens SQLite database at `~/.fetchr/fetchr.db`.
    pub fn open_default() -> Result<Self> {
        let mut db_dir = dirs_next::data_dir().unwrap_or_else(|| PathBuf::from("."));
        db_dir.push("fetchr");
        std::fs::create_dir_all(&db_dir).ok();
        db_dir.push("fetchr.db");

        let conn = Connection::open(&db_dir).map_err(|e| StorageError::Io {
            path: db_dir,
            source: std::io::Error::other(e),
        })?;

        Self::new(conn)
    }

    /// Opens an in-memory SQLite database for unit tests.
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().map_err(|e| StorageError::Io {
            path: PathBuf::from(":memory:"),
            source: std::io::Error::other(e),
        })?;

        Self::new(conn)
    }

    fn init_schema(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "CREATE TABLE IF NOT EXISTS tasks (
                id TEXT PRIMARY KEY,
                url TEXT NOT NULL,
                target_path TEXT NOT NULL,
                total_bytes INTEGER,
                downloaded_bytes INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )",
            [],
        )
        .map_err(|e| StorageError::Io {
            path: PathBuf::from("db"),
            source: std::io::Error::other(e),
        })?;

        Ok(())
    }

    pub fn insert_task(&self, task: &TaskRecord) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO tasks (id, url, target_path, total_bytes, downloaded_bytes, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                task.id,
                task.url,
                task.target_path,
                task.total_bytes,
                task.downloaded_bytes,
                task.status,
                task.created_at,
                task.updated_at,
            ],
        )
        .map_err(|e| StorageError::Io {
            path: PathBuf::from("db"),
            source: std::io::Error::other(e),
        })?;

        Ok(())
    }

    pub fn update_task_status(&self, id: &str, status: &str, downloaded_bytes: u64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE tasks SET status = ?1, downloaded_bytes = ?2, updated_at = ?3 WHERE id = ?4",
            params![status, downloaded_bytes, now, id],
        )
        .map_err(|e| StorageError::Io {
            path: PathBuf::from("db"),
            source: std::io::Error::other(e),
        })?;

        Ok(())
    }

    pub fn get_task(&self, id: &str) -> Result<Option<TaskRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT id, url, target_path, total_bytes, downloaded_bytes, status, created_at, updated_at
                 FROM tasks WHERE id = ?1",
            )
            .map_err(|e| StorageError::Io {
                path: PathBuf::from("db"),
                source: std::io::Error::other(e),
            })?;

        let mut rows = stmt
            .query(params![id])
            .map_err(|e| StorageError::Io {
                path: PathBuf::from("db"),
                source: std::io::Error::other(e),
            })?;

        if let Some(row) = rows.next().map_err(|e| StorageError::Io {
            path: PathBuf::from("db"),
            source: std::io::Error::other(e),
        })? {
            let total_bytes_int: Option<i64> = row.get(3).ok();
            let downloaded_bytes_int: i64 = row.get(4).unwrap_or(0);

            Ok(Some(TaskRecord {
                id: row.get(0).unwrap(),
                url: row.get(1).unwrap(),
                target_path: row.get(2).unwrap(),
                total_bytes: total_bytes_int.map(|b| b as u64),
                downloaded_bytes: downloaded_bytes_int as u64,
                status: row.get(5).unwrap(),
                created_at: row.get(6).unwrap(),
                updated_at: row.get(7).unwrap(),
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_tasks(&self) -> Result<Vec<TaskRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT id, url, target_path, total_bytes, downloaded_bytes, status, created_at, updated_at
                 FROM tasks ORDER BY rowid ASC",
            )
            .map_err(|e| StorageError::Io {
                path: PathBuf::from("db"),
                source: std::io::Error::other(e),
            })?;

        let rows = stmt
            .query_map([], |row| {
                let total_bytes_int: Option<i64> = row.get(3).ok();
                let downloaded_bytes_int: i64 = row.get(4).unwrap_or(0);
                Ok(TaskRecord {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    target_path: row.get(2)?,
                    total_bytes: total_bytes_int.map(|b| b as u64),
                    downloaded_bytes: downloaded_bytes_int as u64,
                    status: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })
            .map_err(|e| StorageError::Io {
                path: PathBuf::from("db"),
                source: std::io::Error::other(e),
            })?;

        let mut tasks = Vec::new();
        for t in rows.flatten() {
            tasks.push(t);
        }

        Ok(tasks)
    }

    pub fn delete_task(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM tasks WHERE id = ?1", params![id])
            .map_err(|e| StorageError::Io {
                path: PathBuf::from("db"),
                source: std::io::Error::other(e),
            })?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_store_crud() {
        let store = TaskStore::open_in_memory().unwrap();
        let now = chrono::Utc::now().to_rfc3339();

        let task = TaskRecord {
            id: "test-123".to_string(),
            url: "https://example.com/file.bin".to_string(),
            target_path: "/tmp/file.bin".to_string(),
            total_bytes: Some(1024),
            downloaded_bytes: 0,
            status: "Queued".to_string(),
            created_at: now.clone(),
            updated_at: now,
        };

        store.insert_task(&task).unwrap();

        let retrieved = store.get_task("test-123").unwrap().unwrap();
        assert_eq!(retrieved.url, "https://example.com/file.bin");
        assert_eq!(retrieved.status, "Queued");

        store.update_task_status("test-123", "Downloading", 512).unwrap();

        let updated = store.get_task("test-123").unwrap().unwrap();
        assert_eq!(updated.status, "Downloading");
        assert_eq!(updated.downloaded_bytes, 512);

        let list = store.list_tasks().unwrap();
        assert_eq!(list.len(), 1);

        store.delete_task("test-123").unwrap();
        assert!(store.get_task("test-123").unwrap().is_none());
    }
}
