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
    calculate_chunk_size, partition_file, AdaptiveScheduler, Chunk, ChunkStatus, ConcurrencyDecision,
    SchedulerConfig,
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

        // Dynamic chunk partitioning based on file size and connection count
        let chunk_size = calculate_chunk_size(total_bytes, request.connections);
        let mut chunks = partition_file(total_bytes, chunk_size);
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
        writer.preallocate(total_bytes).await.ok();
        let writer_arc = Arc::new(writer);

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

        let (work_tx, work_rx) = tokio::sync::mpsc::unbounded_channel::<usize>();
        let mut uncompleted_count = 0usize;
        for c in &chunks {
            if !c.is_completed() {
                work_tx.send(c.index).ok();
                uncompleted_count += 1;
            }
        }

        let remaining_chunks = Arc::new(std::sync::atomic::AtomicUsize::new(uncompleted_count));
        let active_workers = Arc::new(AtomicU64::new(0));
        let work_rx = Arc::new(Mutex::new(work_rx));
        let fatal_error = Arc::new(Mutex::new(None::<DownloadError>));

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

        let spawn_worker = |work_rx: Arc<Mutex<tokio::sync::mpsc::UnboundedReceiver<usize>>>,
                            work_tx: tokio::sync::mpsc::UnboundedSender<usize>,
                            client: HttpClient,
                            url: String,
                            writer: Arc<DiskWriter>,
                            counter: Arc<AtomicU64>,
                            chunks_ref: Arc<Mutex<Vec<Chunk>>>,
                            active: Arc<AtomicU64>,
                            remaining: Arc<std::sync::atomic::AtomicUsize>,
                            fatal: Arc<Mutex<Option<DownloadError>>>,
                            max_retries: u32| {
            active.fetch_add(1, Ordering::Relaxed);
            tokio::spawn(async move {
                loop {
                    if fatal.lock().await.is_some() || remaining.load(Ordering::Relaxed) == 0 {
                        break;
                    }

                    // Attempt to fetch next chunk from queue
                    let chunk_idx = {
                        let mut rx_guard = work_rx.lock().await;
                        match tokio::time::timeout(Duration::from_millis(200), rx_guard.recv()).await {
                            Ok(Some(idx)) => idx,
                            _ => {
                                if remaining.load(Ordering::Relaxed) == 0 {
                                    break;
                                }
                                continue;
                            }
                        }
                    };

                    let chunk_info = {
                        let guard = chunks_ref.lock().await;
                        guard.get(chunk_idx).cloned()
                    };

                    let chunk = match chunk_info {
                        Some(c) => c,
                        None => continue,
                    };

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
                                        // Concurrent zero-lock positional write
                                        if writer.write_at(current_offset, &data).await.is_err() {
                                            chunk_success = false;
                                            break;
                                        }

                                        current_offset += data_len;
                                        counter.fetch_add(data_len, Ordering::Relaxed);
                                    }
                                    Err(e) => {
                                        warn!("Chunk {} download stream error: {}", chunk.index, e);
                                        chunk_success = false;
                                        break;
                                    }
                                }
                            }

                            let mut guard = chunks_ref.lock().await;
                            if let Some(c) = guard.get_mut(chunk.index) {
                                let transferred = current_offset - req_offset;
                                c.downloaded_bytes += transferred;

                                if chunk_success && c.downloaded_bytes >= c.total_size() {
                                    c.status = ChunkStatus::Completed;
                                    remaining.fetch_sub(1, Ordering::Relaxed);
                                } else {
                                    let retries = match c.status {
                                        ChunkStatus::Failed { retries } => retries + 1,
                                        _ => 1,
                                    };
                                    c.status = ChunkStatus::Failed { retries };
                                    if retries <= max_retries {
                                        work_tx.send(chunk.index).ok();
                                    } else {
                                        let mut f = fatal.lock().await;
                                        *f = Some(DownloadError::MaxRetriesExceeded {
                                            max: max_retries,
                                            last_error: format!("Chunk {} failed after {} attempts", chunk.index, retries),
                                        });
                                    }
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
                                if retries <= max_retries {
                                    work_tx.send(chunk.index).ok();
                                } else {
                                    let mut f = fatal.lock().await;
                                    *f = Some(DownloadError::MaxRetriesExceeded {
                                        max: max_retries,
                                        last_error: format!("Chunk {} failed after {} attempts: {}", chunk.index, retries, e),
                                    });
                                }
                            }
                        }
                    }
                }
                active.fetch_sub(1, Ordering::Relaxed);
            });
        };

        let initial_workers = request.connections.max(1);
        for _ in 0..initial_workers {
            spawn_worker(
                work_rx.clone(),
                work_tx.clone(),
                self.http_client.clone(),
                remote_meta.final_url.clone(),
                writer_arc.clone(),
                downloaded_bytes_counter.clone(),
                chunks_arc.clone(),
                active_workers.clone(),
                remaining_chunks.clone(),
                fatal_error.clone(),
                request.max_retries,
            );
        }

        let mut last_save = Instant::now();

        while remaining_chunks.load(Ordering::Relaxed) > 0 {
            if let Some(err) = fatal_error.lock().await.take() {
                return Err(err);
            }

            tokio::time::sleep(Duration::from_millis(100)).await;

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
            let active = active_workers.load(Ordering::Relaxed) as usize;

            if request.adaptive {
                if let ConcurrencyDecision::Increase(new_concurrency) = adaptive_scheduler.evaluate(current_speed) {
                    if active < new_concurrency && remaining_chunks.load(Ordering::Relaxed) > active {
                        spawn_worker(
                            work_rx.clone(),
                            work_tx.clone(),
                            self.http_client.clone(),
                            remote_meta.final_url.clone(),
                            writer_arc.clone(),
                            downloaded_bytes_counter.clone(),
                            chunks_arc.clone(),
                            active_workers.clone(),
                            remaining_chunks.clone(),
                            fatal_error.clone(),
                            request.max_retries,
                        );
                    }
                }
            }

            emit(DownloadEvent::Progress(DownloadProgress {
                id,
                downloaded_bytes: downloaded,
                total_bytes: Some(total_bytes),
                current_speed_bps: current_speed,
                average_speed_bps: current_speed,
                eta,
                percentage,
                active_connections: active,
            }));

            // Periodically save sidecar metadata every 2 seconds
            if last_save.elapsed() >= Duration::from_secs(2) {
                last_save = Instant::now();
                let mut m = sidecar_meta.lock().await;
                let guard = chunks_arc.lock().await;
                m.chunks = guard.clone();
                m.downloaded_bytes = downloaded;
                m.save().await.ok();
            }
        }

        // Flush & sync all to disk
        writer_arc.sync_all().await?;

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

        let writer = DiskWriter::create_or_open(target_path, is_resuming).await?;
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
