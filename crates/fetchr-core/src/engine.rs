use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::StatusCode;
use tokio::sync::Mutex;
use tracing::{info, warn};

use fetchr_http::{HttpClient, HttpClientConfig, RemoteMetadata};
use fetchr_scheduler::{
    partition_file, AdaptiveScheduler, ChunkStatus, SchedulerConfig, DEFAULT_CHUNK_SIZE,
};
use fetchr_storage::{extract_filename, resolve_unique_path, DiskWriter, DownloadMetadata};

use crate::error::{DownloadError, Result};
use crate::model::{
    DownloadEvent, DownloadId, DownloadProgress, DownloadRequest, DownloadStatus,
};
use crate::retry::RetryPolicy;

pub struct DownloadEngine {
    http_client: HttpClient,
}

impl Default for DownloadEngine {
    fn default() -> Self {
        Self::new(HttpClientConfig::default()).expect("Failed to create DownloadEngine")
    }
}

impl DownloadEngine {
    pub fn new(config: HttpClientConfig) -> Result<Self> {
        let http_client = HttpClient::new(config)?;
        Ok(Self { http_client })
    }

    /// Executes a download request end-to-end with range chunking, adaptive scheduling, and integrity checks.
    pub async fn execute<F>(
        &self,
        request: DownloadRequest,
        progress_cb: Option<F>,
    ) -> Result<PathBuf>
    where
        F: Fn(DownloadEvent) + Send + Sync + 'static,
    {
        let id = DownloadId::new();
        let callback = progress_cb.map(Arc::new);

        let cb_clone = callback.clone();
        let emit = move |event: DownloadEvent| {
            if let Some(ref cb) = cb_clone {
                cb(event);
            }
        };

        emit(DownloadEvent::StatusChanged {
            id,
            status: DownloadStatus::Preparing,
        });

        // 1. Probe Remote Resource Metadata
        let remote_meta = self.http_client.probe_metadata(&request.url).await?;

        // 2. Resolve Target Output Path
        let target_path = self.resolve_target_path(&request, &remote_meta);

        // 3. Decide Parallel Range Download vs Single-Stream Sequential
        let can_parallel = remote_meta.accept_ranges
            && remote_meta.content_length.map(|len| len > 1024 * 1024).unwrap_or(false)
            && request.connections > 1;

        if can_parallel {
            info!("Server supports byte ranges. Initializing parallel chunk download.");
            self.execute_parallel_download(id, &request, &remote_meta, &target_path, &emit)
                .await?;
        } else {
            info!("Single-stream download mode selected.");
            self.execute_single_stream_download(id, &request, &remote_meta, &target_path, &emit)
                .await?;
        }

        // 4. Integrity Check (if requested)
        if let Some(ref checksum) = request.checksum {
            emit(DownloadEvent::StatusChanged {
                id,
                status: DownloadStatus::VerifyingIntegrity,
            });

            info!("Verifying file integrity against expected checksum...");
            fetchr_integrity::verify_file(&target_path, checksum).await?;
            info!("Integrity verification succeeded!");
        }

        // 5. Complete
        emit(DownloadEvent::StatusChanged {
            id,
            status: DownloadStatus::Completed,
        });

        let file_size = tokio::fs::metadata(&target_path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);

        emit(DownloadEvent::Completed {
            id,
            final_path: target_path.clone(),
            total_bytes: file_size,
        });

        Ok(target_path)
    }

    /// Parallel Multi-Chunk Range Downloader
    async fn execute_parallel_download<F>(
        &self,
        id: DownloadId,
        request: &DownloadRequest,
        remote_meta: &RemoteMetadata,
        target_path: &Path,
        emit: &F,
    ) -> Result<()>
    where
        F: Fn(DownloadEvent) + Send + Sync + 'static,
    {
        let total_bytes = remote_meta
            .content_length
            .ok_or_else(|| DownloadError::InvalidConfig("Content-Length required for range download".to_string()))?;

        // Partition file into chunks
        let mut chunks = partition_file(total_bytes, DEFAULT_CHUNK_SIZE);
        let meta_path = DownloadMetadata::meta_path_for(target_path);

        let mut start_bytes = 0u64;
        let is_resuming = request.allow_resume && meta_path.exists() && target_path.exists();

        if is_resuming {
            if let Ok(saved_meta) = DownloadMetadata::load(&meta_path).await {
                if saved_meta.is_compatible_for_resume(
                    remote_meta.content_length,
                    remote_meta.etag.as_deref(),
                ) && !saved_meta.chunks.is_empty() {
                    chunks = saved_meta.chunks;
                    for c in &chunks {
                        start_bytes += c.downloaded_bytes;
                    }
                    info!("Resuming parallel download with {} chunks, already retrieved {} bytes", chunks.len(), start_bytes);
                }
            }
        }

        let writer = DiskWriter::create_or_open(target_path, is_resuming).await?;
        let writer_arc = Arc::new(Mutex::new(writer));

        // Preallocate disk space
        {
            let mut w = writer_arc.lock().await;
            w.preallocate(total_bytes).await.ok();
        }

        let sidecar_meta = Arc::new(Mutex::new(DownloadMetadata::new(
            &request.url,
            target_path,
            Some(total_bytes),
            remote_meta.etag.clone(),
            remote_meta.last_modified.clone(),
            true,
        )));

        {
            let mut meta = sidecar_meta.lock().await;
            meta.chunks = chunks.clone();
            meta.downloaded_bytes = start_bytes;
            meta.save().await.ok();
        }

        let downloaded_bytes_counter = Arc::new(AtomicU64::new(start_bytes));
        let chunks_arc = Arc::new(Mutex::new(chunks));
        let start_time = Instant::now();

        emit(DownloadEvent::StatusChanged {
            id,
            status: DownloadStatus::Downloading,
        });

        // Adaptive Scheduler Setup
        let mut adaptive_scheduler = AdaptiveScheduler::new(
            request.connections,
            SchedulerConfig {
                min_concurrency: 1,
                max_concurrency: request.connections.max(16),
                ..Default::default()
            },
        );

        let active_workers = Arc::new(AtomicU64::new(0));

        loop {
            // Check if all chunks completed
            let all_done = {
                let guard = chunks_arc.lock().await;
                guard.iter().all(|c| c.is_completed())
            };

            if all_done {
                break;
            }

            // Find pending/failed chunk to process
            let chunk_to_download = {
                let mut guard = chunks_arc.lock().await;
                guard.iter_mut().find_map(|c| {
                    if c.status == ChunkStatus::Pending || matches!(c.status, ChunkStatus::Failed { .. }) {
                        c.status = ChunkStatus::Downloading;
                        Some(c.clone())
                    } else {
                        None
                    }
                })
            };

            let current_concurrency = if request.adaptive {
                adaptive_scheduler.current_concurrency()
            } else {
                request.connections
            };

            let active_count = active_workers.load(Ordering::Relaxed) as usize;

            if let Some(chunk) = chunk_to_download {
                if active_count < current_concurrency {
                    active_workers.fetch_add(1, Ordering::Relaxed);

                    let client = self.http_client.clone();
                    let url = remote_meta.final_url.clone();
                    let writer_clone = writer_arc.clone();
                    let counter_clone = downloaded_bytes_counter.clone();
                    let chunks_ref = chunks_arc.clone();
                    let active_ref = active_workers.clone();
                    let meta_ref = sidecar_meta.clone();

                    tokio::spawn(async move {
                        let req_offset = chunk.current_request_offset();
                        let fetch_res = client
                            .fetch_stream(&url, req_offset, Some(chunk.end_offset))
                            .await;

                        match fetch_res {
                            Ok((_, _, response)) => {
                                let mut stream = response.bytes_stream();
                                let mut current_offset = req_offset;
                                let mut chunk_success = true;

                                while let Some(chunk_res) = stream.next().await {
                                    match chunk_res {
                                        Ok(data) => {
                                            let data_len = data.len() as u64;
                                            let mut w = writer_clone.lock().await;
                                            if w.write_at(current_offset, &data).await.is_err() {
                                                chunk_success = false;
                                                break;
                                            }

                                            current_offset += data_len;
                                            counter_clone.fetch_add(data_len, Ordering::Relaxed);

                                            let mut guard = chunks_ref.lock().await;
                                            if let Some(c) = guard.get_mut(chunk.index) {
                                                c.downloaded_bytes += data_len;
                                            }
                                        }
                                        Err(e) => {
                                            warn!("Chunk {} download error: {}", chunk.index, e);
                                            chunk_success = false;
                                            break;
                                        }
                                    }
                                }

                                let mut guard = chunks_ref.lock().await;
                                if let Some(c) = guard.get_mut(chunk.index) {
                                    if chunk_success && c.downloaded_bytes >= c.total_size() {
                                        c.status = ChunkStatus::Completed;
                                    } else {
                                        let retries = match c.status {
                                            ChunkStatus::Failed { retries } => retries + 1,
                                            _ => 1,
                                        };
                                        c.status = ChunkStatus::Failed { retries };
                                    }
                                }
                            }
                            Err(e) => {
                                warn!("Failed to request chunk {}: {}", chunk.index, e);
                                let mut guard = chunks_ref.lock().await;
                                if let Some(c) = guard.get_mut(chunk.index) {
                                    let retries = match c.status {
                                        ChunkStatus::Failed { retries } => retries + 1,
                                        _ => 1,
                                    };
                                    c.status = ChunkStatus::Failed { retries };
                                }
                            }
                        }

                        // Save progress
                        {
                            let mut m = meta_ref.lock().await;
                            let guard = chunks_ref.lock().await;
                            m.chunks = guard.clone();
                            m.downloaded_bytes = counter_clone.load(Ordering::Relaxed);
                            m.save().await.ok();
                        }

                        active_ref.fetch_sub(1, Ordering::Relaxed);
                    });
                } else {
                    // Revert chunk status back to pending since worker limit reached
                    let mut guard = chunks_arc.lock().await;
                    if let Some(c) = guard.get_mut(chunk.index) {
                        c.status = ChunkStatus::Pending;
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            } else if active_count > 0 {
                tokio::time::sleep(Duration::from_millis(100)).await;
            } else {
                // No active workers and no pending chunks -> check for persistent failures
                let guard = chunks_arc.lock().await;
                let failed_count = guard
                    .iter()
                    .filter(|c| matches!(c.status, ChunkStatus::Failed { retries } if retries >= request.max_retries))
                    .count();

                if failed_count > 0 {
                    return Err(DownloadError::MaxRetriesExceeded {
                        max: request.max_retries,
                        last_error: format!("{} chunks failed repeatedly", failed_count),
                    });
                }
            }

            // Emit Progress Event
            let downloaded = downloaded_bytes_counter.load(Ordering::Relaxed);
            let elapsed = start_time.elapsed().as_secs_f64();
            let current_speed = if elapsed > 0.0 {
                ((downloaded - start_bytes) as f64 / elapsed) as u64
            } else {
                0
            };

            let eta = if total_bytes > downloaded && current_speed > 0 {
                Some(Duration::from_secs((total_bytes - downloaded) / current_speed))
            } else {
                None
            };

            let percentage = Some((downloaded as f64 / total_bytes as f64) * 100.0);

            if request.adaptive {
                adaptive_scheduler.evaluate(current_speed);
            }

            emit(DownloadEvent::Progress(DownloadProgress {
                id,
                downloaded_bytes: downloaded,
                total_bytes: Some(total_bytes),
                current_speed_bps: current_speed,
                average_speed_bps: current_speed,
                eta,
                percentage,
                active_connections: active_workers.load(Ordering::Relaxed) as usize,
            }));
        }

        // Flush & cleanup
        {
            let mut w = writer_arc.lock().await;
            w.sync_all().await?;
        }

        let m = sidecar_meta.lock().await;
        m.cleanup().await.ok();

        Ok(())
    }

    /// Fallback Single-Stream Sequential Downloader
    async fn execute_single_stream_download<F>(
        &self,
        id: DownloadId,
        request: &DownloadRequest,
        remote_meta: &RemoteMetadata,
        target_path: &Path,
        emit: &F,
    ) -> Result<()>
    where
        F: Fn(DownloadEvent) + Send + Sync + 'static,
    {
        let meta_path = DownloadMetadata::meta_path_for(target_path);
        let mut start_byte: u64 = 0;
        let is_resuming = if request.allow_resume && meta_path.exists() && target_path.exists() {
            if let Ok(saved_meta) = DownloadMetadata::load(&meta_path).await {
                if saved_meta.is_compatible_for_resume(
                    remote_meta.content_length,
                    remote_meta.etag.as_deref(),
                ) {
                    let file_len = tokio::fs::metadata(target_path)
                        .await
                        .map(|m| m.len())
                        .unwrap_or(0);

                    if let Some(total) = remote_meta.content_length {
                        if file_len == total {
                            info!("File is already completely downloaded: {:?}", target_path);
                            saved_meta.cleanup().await.ok();
                            return Ok(());
                        }
                    }
                    start_byte = file_len;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };

        let mut writer = DiskWriter::create_or_open(target_path, is_resuming).await?;
        if let Some(total) = remote_meta.content_length {
            writer.preallocate(total).await.ok();
        }

        let mut sidecar_meta = DownloadMetadata::new(
            &request.url,
            target_path,
            remote_meta.content_length,
            remote_meta.etag.clone(),
            remote_meta.last_modified.clone(),
            remote_meta.accept_ranges,
        );
        sidecar_meta.downloaded_bytes = start_byte;
        sidecar_meta.save().await.ok();

        let retry_policy = RetryPolicy {
            max_retries: request.max_retries,
            ..Default::default()
        };

        let mut attempt = 0;
        let mut downloaded_bytes = start_byte;
        let total_bytes = remote_meta.content_length;
        let start_time = Instant::now();

        emit(DownloadEvent::StatusChanged {
            id,
            status: DownloadStatus::Downloading,
        });

        loop {
            let fetch_res = self
                .http_client
                .fetch_stream(&remote_meta.final_url, downloaded_bytes, None)
                .await;

            match fetch_res {
                Ok((status, _, response)) => {
                    if status != StatusCode::OK && status != StatusCode::PARTIAL_CONTENT {
                        let err = DownloadError::Http(fetchr_http::HttpError::HttpStatus {
                            status: status.as_u16(),
                            message: status.canonical_reason().unwrap_or("Unknown").to_string(),
                        });
                        if !retry_policy.is_retryable(&err) || attempt >= request.max_retries {
                            sidecar_meta.status = fetchr_storage::MetadataStatus::Failed;
                            sidecar_meta.save().await.ok();
                            emit(DownloadEvent::Failed {
                                id,
                                error: err.to_string(),
                            });
                            return Err(err);
                        }
                    }

                    let mut stream = response.bytes_stream();
                    let mut last_tick = Instant::now();
                    let mut bytes_since_tick: u64 = 0;
                    let mut stream_failed = false;

                    while let Some(chunk_res) = stream.next().await {
                        match chunk_res {
                            Ok(chunk) => {
                                if let Err(e) = writer.write_chunk(&chunk).await {
                                    let err = DownloadError::Storage(e);
                                    emit(DownloadEvent::Failed {
                                        id,
                                        error: err.to_string(),
                                    });
                                    return Err(err);
                                }

                                let chunk_len = chunk.len() as u64;
                                downloaded_bytes += chunk_len;
                                bytes_since_tick += chunk_len;

                                sidecar_meta.downloaded_bytes = downloaded_bytes;

                                let now = Instant::now();
                                let elapsed_since_tick = now.duration_since(last_tick);

                                if elapsed_since_tick >= Duration::from_millis(100) {
                                    let current_speed = (bytes_since_tick as f64
                                        / elapsed_since_tick.as_secs_f64())
                                        as u64;
                                    let total_elapsed = now.duration_since(start_time);
                                    let total_transferred = downloaded_bytes - start_byte;
                                    let avg_speed = if total_elapsed.as_secs_f64() > 0.0 {
                                        (total_transferred as f64 / total_elapsed.as_secs_f64())
                                            as u64
                                    } else {
                                        0
                                    };

                                    let eta = total_bytes.and_then(|tot| {
                                        if tot > downloaded_bytes && current_speed > 0 {
                                            Some(Duration::from_secs(
                                                (tot - downloaded_bytes) / current_speed,
                                            ))
                                        } else {
                                            None
                                        }
                                    });

                                    let percentage = total_bytes
                                        .map(|tot| (downloaded_bytes as f64 / tot as f64) * 100.0);

                                    emit(DownloadEvent::Progress(DownloadProgress {
                                        id,
                                        downloaded_bytes,
                                        total_bytes,
                                        current_speed_bps: current_speed,
                                        average_speed_bps: avg_speed,
                                        eta,
                                        percentage,
                                        active_connections: 1,
                                    }));

                                    last_tick = now;
                                    bytes_since_tick = 0;
                                    sidecar_meta.save().await.ok();
                                }
                            }
                            Err(e) => {
                                warn!("Stream interrupted: {}", e);
                                stream_failed = true;
                                break;
                            }
                        }
                    }

                    if !stream_failed {
                        break;
                    }
                }
                Err(err) => {
                    let download_err = DownloadError::Http(err);
                    if !retry_policy.is_retryable(&download_err) {
                        emit(DownloadEvent::Failed {
                            id,
                            error: download_err.to_string(),
                        });
                        return Err(download_err);
                    }
                }
            }

            attempt += 1;
            if attempt > request.max_retries {
                let err = DownloadError::MaxRetriesExceeded {
                    max: request.max_retries,
                    last_error: "Stream interrupted repeatedly".to_string(),
                };
                emit(DownloadEvent::Failed {
                    id,
                    error: err.to_string(),
                });
                return Err(err);
            }

            let backoff = retry_policy.calculate_delay(attempt);
            emit(DownloadEvent::StatusChanged {
                id,
                status: DownloadStatus::Retrying {
                    attempt,
                    next_retry_in: backoff,
                },
            });
            tokio::time::sleep(backoff).await;
        }

        writer.sync_all().await?;
        sidecar_meta.cleanup().await.ok();

        Ok(())
    }

    fn resolve_target_path(
        &self,
        request: &DownloadRequest,
        remote_meta: &RemoteMetadata,
    ) -> PathBuf {
        let base_name = if let Some(ref explicit_file) = request.output_file {
            explicit_file
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("download.bin")
                .to_string()
        } else {
            extract_filename(&request.url, remote_meta.content_disposition.as_deref())
        };

        let dir = if let Some(ref explicit_dir) = request.output_dir {
            explicit_dir.clone()
        } else if let Some(ref explicit_file) = request.output_file {
            explicit_file
                .parent()
                .unwrap_or_else(|| Path::new(""))
                .to_path_buf()
        } else {
            PathBuf::from(".")
        };

        let initial_path = dir.join(base_name);

        if request.allow_resume && initial_path.exists() {
            let meta_path = DownloadMetadata::meta_path_for(&initial_path);
            if meta_path.exists() {
                return initial_path;
            }
        }

        if request.output_file.is_some() {
            initial_path
        } else {
            resolve_unique_path(&initial_path)
        }
    }
}
