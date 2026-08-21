use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use tokio::fs::{File, OpenOptions};
use tokio::io::{AsyncSeekExt, AsyncWriteExt, BufWriter};

use crate::error::{Result, StorageError};

/// Bounded-buffer streaming disk writer with seek and resume support.
pub struct DiskWriter {
    path: PathBuf,
    writer: BufWriter<File>,
    current_position: u64,
}

impl DiskWriter {
    /// Opens or creates a target file for writing.
    pub async fn create_or_open(path: impl AsRef<Path>, resume: bool) -> Result<Self> {
        let path = path.as_ref().to_path_buf();

        if let Some(parent) = path.parent() {
            if !parent.exists() {
                tokio::fs::create_dir_all(parent).await.map_err(|e| StorageError::Io {
                    path: parent.to_path_buf(),
                    source: e,
                })?;
            }
        }

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(!resume)
            .open(&path)
            .await
            .map_err(|e| StorageError::Io {
                path: path.clone(),
                source: e,
            })?;

        let initial_len = file.metadata().await.map_err(|e| StorageError::Io {
            path: path.clone(),
            source: e,
        })?.len();

        let initial_pos = if resume { initial_len } else { 0 };

        let mut writer = BufWriter::with_capacity(128 * 1024, file); // 128KB buffer
        if initial_pos > 0 {
            writer
                .seek(SeekFrom::Start(initial_pos))
                .await
                .map_err(|e| StorageError::Io {
                    path: path.clone(),
                    source: e,
                })?;
        }

        Ok(Self {
            path,
            writer,
            current_position: initial_pos,
        })
    }

    /// Pre-allocates space on disk if known.
    pub async fn preallocate(&mut self, total_bytes: u64) -> Result<()> {
        if total_bytes > 0 {
            let file = self.writer.get_ref();
            let current_len = file.metadata().await.map_err(|e| StorageError::Io {
                path: self.path.clone(),
                source: e,
            })?.len();

            if current_len < total_bytes {
                file.set_len(total_bytes).await.map_err(|e| StorageError::Io {
                    path: self.path.clone(),
                    source: e,
                })?;
            }
        }
        Ok(())
    }

    /// Seeks to specific offset in file.
    pub async fn seek(&mut self, offset: u64) -> Result<()> {
        self.writer.flush().await.map_err(|e| StorageError::Io {
            path: self.path.clone(),
            source: e,
        })?;
        self.writer
            .seek(SeekFrom::Start(offset))
            .await
            .map_err(|e| StorageError::Io {
                path: self.path.clone(),
                source: e,
            })?;
        self.current_position = offset;
        Ok(())
    }

    /// Writes a slice of bytes to the file at current position.
    pub async fn write_chunk(&mut self, chunk: &[u8]) -> Result<usize> {
        self.writer.write_all(chunk).await.map_err(|e| StorageError::Io {
            path: self.path.clone(),
            source: e,
        })?;
        self.current_position += chunk.len() as u64;
        Ok(chunk.len())
    }

    /// Writes a slice of bytes to the file at a specific offset.
    pub async fn write_at(&mut self, offset: u64, chunk: &[u8]) -> Result<usize> {
        self.seek(offset).await?;
        self.write_chunk(chunk).await
    }

    /// Flushes writer buffers to disk.
    pub async fn flush(&mut self) -> Result<()> {
        self.writer.flush().await.map_err(|e| StorageError::Io {
            path: self.path.clone(),
            source: e,
        })?;
        Ok(())
    }

    /// Syncs OS file buffers to underlying physical disk.
    pub async fn sync_all(&mut self) -> Result<()> {
        self.flush().await?;
        self.writer
            .get_ref()
            .sync_all()
            .await
            .map_err(|e| StorageError::Io {
                path: self.path.clone(),
                source: e,
            })?;
        Ok(())
    }

    /// Returns current write position.
    pub fn position(&self) -> u64 {
        self.current_position
    }

    /// Returns reference to target path.
    pub fn path(&self) -> &Path {
        &self.path
    }
}
