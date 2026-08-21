use fetchr_storage::TaskRecord;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IpcRequest {
    AddDownload {
        url: String,
        output: Option<String>,
        connections: Option<usize>,
    },
    PauseDownload {
        id: String,
    },
    ResumeDownload {
        id: String,
    },
    CancelDownload {
        id: String,
    },
    ListDownloads,
    GetStatus {
        id: String,
    },
    SetSpeedLimit {
        bytes_per_sec: Option<u64>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IpcResponse {
    Success { message: String },
    TaskAdded { id: String },
    TaskList { tasks: Vec<TaskRecord> },
    TaskStatus { task: Option<TaskRecord> },
    Error { error: String },
}
