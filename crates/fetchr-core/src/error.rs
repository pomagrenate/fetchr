use thiserror::Error;

#[derive(Error, Debug)]
pub enum DownloadError {
    #[error("HTTP error: {0}")]
    Http(#[from] fetchr_http::HttpError),

    #[error("Storage error: {0}")]
    Storage(#[from] fetchr_storage::StorageError),

    #[error("Integrity verification error: {0}")]
    Integrity(#[from] fetchr_integrity::IntegrityError),

    #[error("Maximum retries ({max}) exceeded: {last_error}")]
    MaxRetriesExceeded { max: u32, last_error: String },

    #[error("Download cancelled")]
    Cancelled,

    #[error("Resume state incompatible: {0}")]
    ResumeIncompatible(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),
}

pub type Result<T> = std::result::Result<T, DownloadError>;
