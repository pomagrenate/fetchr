use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

use crate::error::{Result, StorageError};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum MetadataStatus {
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadMetadata {
    pub url: String,
    pub target_path: PathBuf,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub accept_ranges: bool,
    pub status: MetadataStatus,
    pub updated_at: String,
    #[serde(default)]
    pub chunks: Vec<fetchr_scheduler::Chunk>,
}

impl DownloadMetadata {
    pub fn new(
        url: impl Into<String>,
        target_path: impl Into<PathBuf>,
        total_bytes: Option<u64>,
        etag: Option<String>,
        last_modified: Option<String>,
        accept_ranges: bool,
    ) -> Self {
        Self {
            url: url.into(),
            target_path: target_path.into(),
            total_bytes,
            downloaded_bytes: 0,
            etag,
            last_modified,
            accept_ranges,
            status: MetadataStatus::Queued,
            updated_at: chrono::Utc::now().to_rfc3339(),
            chunks: Vec::new(),
        }
    }

    /// Computes sidecar metadata path (e.g. `file.zip.fetchr`).
    pub fn meta_path_for(target_path: &Path) -> PathBuf {
        let mut meta_name = target_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("download")
            .to_string();
        meta_name.push_str(".fetchr");
        target_path.with_file_name(meta_name)
    }

    /// Saves metadata to `.fetchr` file atomically.
    pub async fn save(&mut self) -> Result<()> {
        self.updated_at = chrono::Utc::now().to_rfc3339();
        let meta_path = Self::meta_path_for(&self.target_path);
        let content = serde_json::to_string_pretty(self)?;

        tokio::fs::write(&meta_path, content)
            .await
            .map_err(|e| StorageError::Io {
                path: meta_path,
                source: e,
            })?;

        Ok(())
    }

    /// Loads metadata from a `.fetchr` file.
    pub async fn load(meta_path: &Path) -> Result<Self> {
        let content = tokio::fs::read_to_string(meta_path)
            .await
            .map_err(|e| StorageError::Io {
                path: meta_path.to_path_buf(),
                source: e,
            })?;

        let meta: Self = serde_json::from_str(&content)?;
        Ok(meta)
    }

    /// Removes `.fetchr` file from disk.
    pub async fn cleanup(&self) -> Result<()> {
        let meta_path = Self::meta_path_for(&self.target_path);
        if meta_path.exists() {
            tokio::fs::remove_file(&meta_path)
                .await
                .map_err(|e| StorageError::Io {
                    path: meta_path,
                    source: e,
                })?;
        }
        Ok(())
    }

    /// Checks if a resume attempt matches remote resource metadata.
    pub fn is_compatible_for_resume(
        &self,
        remote_total: Option<u64>,
        remote_etag: Option<&str>,
    ) -> bool {
        if !self.accept_ranges {
            return false;
        }

        if let (Some(local_total), Some(remote_tot)) = (self.total_bytes, remote_total) {
            if local_total != remote_tot {
                return false;
            }
        }

        if let (Some(local_etag), Some(remote_tag)) = (self.etag.as_deref(), remote_etag) {
            if local_etag != remote_tag {
                return false;
            }
        }

        true
    }
}
