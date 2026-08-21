use std::path::PathBuf;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DownloadId(pub Uuid);

impl DownloadId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for DownloadId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for DownloadId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadRequest {
    pub url: String,
    pub output_file: Option<PathBuf>,
    pub output_dir: Option<PathBuf>,
    pub allow_resume: bool,
    pub max_retries: u32,
    pub connections: usize,
    pub adaptive: bool,
    pub checksum: Option<fetchr_integrity::Checksum>,
}

impl DownloadRequest {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            output_file: None,
            output_dir: None,
            allow_resume: true,
            max_retries: 5,
            connections: 4,
            adaptive: true,
            checksum: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadStatus {
    Queued,
    Preparing,
    Downloading,
    Paused,
    VerifyingIntegrity,
    Retrying { attempt: u32, next_retry_in: Duration },
    Completed,
    Failed(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub id: DownloadId,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub current_speed_bps: u64,
    pub average_speed_bps: u64,
    pub eta: Option<Duration>,
    pub percentage: Option<f64>,
    pub active_connections: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DownloadEvent {
    StatusChanged { id: DownloadId, status: DownloadStatus },
    Progress(DownloadProgress),
    Completed { id: DownloadId, final_path: PathBuf, total_bytes: u64 },
    Failed { id: DownloadId, error: String },
}
