use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use crate::error::{Result, StorageError};

/// High-performance concurrent streaming disk writer with zero-lock positional writes.
///
/// Uses OS-level positional writes (`seek_write` on Windows, `write_all_at` on Unix)
/// to allow multiple worker threads to stream chunks concurrently into a preallocated file
/// without acquiring a shared mutex or thrashing buffer flushes.
pub struct DiskWriter {
    path: PathBuf,
    file: Arc<File>,
    current_position: AtomicU64,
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
            .map_err(|e| StorageError::Io {
                path: path.clone(),
                source: e,
            })?;

        let initial_len = file.metadata().map_err(|e| StorageError::Io {
            path: path.clone(),
            source: e,
        })?.len();

        let initial_pos = if resume { initial_len } else { 0 };

        Ok(Self {
            path,
            file: Arc::new(file),
            current_position: AtomicU64::new(initial_pos),
        })
    }

    /// Pre-allocates space on disk if known.
    pub async fn preallocate(&self, total_bytes: u64) -> Result<()> {
        if total_bytes > 0 {
            let current_len = self.file.metadata().map_err(|e| StorageError::Io {
                path: self.path.clone(),
                source: e,
            })?.len();

            if current_len < total_bytes {
                self.file.set_len(total_bytes).map_err(|e| StorageError::Io {
                    path: self.path.clone(),
                    source: e,
                })?;
            }
        }
        Ok(())
    }

    /// Seeks to specific offset for sequential writes.
    pub async fn seek(&self, offset: u64) -> Result<()> {
        self.current_position.store(offset, Ordering::SeqCst);
        Ok(())
    }

    /// Writes a slice of bytes sequentially to the file at current position.
    pub async fn write_chunk(&self, chunk: &[u8]) -> Result<usize> {
        let offset = self.current_position.fetch_add(chunk.len() as u64, Ordering::SeqCst);
        self.write_at(offset, chunk).await
    }

    /// Writes a slice of bytes to the file at a specific offset with zero mutex locking.
    /// Multiple threads can invoke this simultaneously on non-overlapping ranges.
    pub async fn write_at(&self, offset: u64, chunk: &[u8]) -> Result<usize> {
        if chunk.is_empty() {
            return Ok(0);
        }

        #[cfg(windows)]
        {
            use std::os::windows::fs::FileExt;
            let mut written = 0;
            while written < chunk.len() {
                let n = self.file.seek_write(&chunk[written..], offset + written as u64)
                    .map_err(|e| StorageError::Io {
                        path: self.path.clone(),
                        source: e,
                    })?;
                if n == 0 {
                    break;
                }
                written += n;
            }
            Ok(written)
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::FileExt;
            self.file.write_all_at(chunk, offset)
                .map_err(|e| StorageError::Io {
                    path: self.path.clone(),
                    source: e,
                })?;
            Ok(chunk.len())
        }

        #[cfg(not(any(windows, unix)))]
        {
            use std::io::{Seek, SeekFrom, Write};
            let mut f = self.file.try_clone().map_err(|e| StorageError::Io {
                path: self.path.clone(),
                source: e,
            })?;
            f.seek(SeekFrom::Start(offset)).map_err(|e| StorageError::Io {
                path: self.path.clone(),
                source: e,
            })?;
            f.write_all(chunk).map_err(|e| StorageError::Io {
                path: self.path.clone(),
                source: e,
            })?;
            Ok(chunk.len())
        }
    }

    /// Flushes writer buffers to disk (no-op for direct positional writes).
    pub async fn flush(&self) -> Result<()> {
        Ok(())
    }

    /// Syncs OS file buffers to underlying physical disk.
    pub async fn sync_all(&self) -> Result<()> {
        self.file.sync_all().map_err(|e| StorageError::Io {
            path: self.path.clone(),
            source: e,
        })?;
        Ok(())
    }

    /// Returns current write position.
    pub fn position(&self) -> u64 {
        self.current_position.load(Ordering::SeqCst)
    }

    /// Returns reference to target path.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[tokio::test]
    async fn test_concurrent_positional_writes() {
        let test_path = std::env::temp_dir().join(format!(
            "fetchr_test_write_{}.bin",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let writer = Arc::new(DiskWriter::create_or_open(&test_path, false).await.unwrap());
        writer.preallocate(300).await.unwrap();

        let w1 = writer.clone();
        let h1 = tokio::spawn(async move {
            w1.write_at(0, &[b'A'; 100]).await.unwrap();
        });

        let w2 = writer.clone();
        let h2 = tokio::spawn(async move {
            w2.write_at(100, &[b'B'; 100]).await.unwrap();
        });

        let w3 = writer.clone();
        let h3 = tokio::spawn(async move {
            w3.write_at(200, &[b'C'; 100]).await.unwrap();
        });

        h1.await.unwrap();
        h2.await.unwrap();
        h3.await.unwrap();

        writer.sync_all().await.unwrap();

        let mut content = Vec::new();
        let mut f = File::open(&test_path).unwrap();
        f.read_to_end(&mut content).unwrap();
        let _ = std::fs::remove_file(&test_path);

        assert_eq!(content.len(), 300);
        assert_eq!(&content[0..100], &[b'A'; 100]);
        assert_eq!(&content[100..200], &[b'B'; 100]);
        assert_eq!(&content[200..300], &[b'C'; 100]);
    }
}
