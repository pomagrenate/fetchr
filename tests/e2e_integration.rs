use fetchr_core::{DownloadRequest, QueueManager, RateLimiter};
use fetchr_daemon::ipc::{IpcRequest, IpcResponse};
use fetchr_daemon::service::DaemonService;
use fetchr_integrity::{verify_file, Checksum};
use fetchr_scheduler::{partition_file, AdaptiveScheduler, SchedulerConfig};
use fetchr_storage::TaskStore;
use std::io::Write;
use tempfile::NamedTempFile;

#[tokio::test]
async fn test_full_pipeline_e2e_integration() {
    // 1. Task Persistence Store & Queue Manager
    let store = TaskStore::open_in_memory().unwrap();
    let queue = QueueManager::new(store, 2);

    let req1 = DownloadRequest::new("https://example.com/iso1.iso");
    let req2 = DownloadRequest::new("https://example.com/iso2.iso");

    let task1 = queue.enqueue(&req1).unwrap();
    let _task2 = queue.enqueue(&req2).unwrap();

    assert_eq!(queue.list().unwrap().len(), 2);
    let next_task = queue.poll_next_queued().unwrap().unwrap();
    assert_eq!(next_task.id, task1.id);

    // 2. Scheduler Partitioning & Adaptive Scaling
    let chunks = partition_file(100 * 1024 * 1024, 8 * 1024 * 1024);
    assert!(chunks.len() >= 12);

    let mut scheduler = AdaptiveScheduler::new(4, SchedulerConfig::default());
    assert_eq!(scheduler.current_concurrency(), 4);

    // 3. Bandwidth Limiter
    let limiter = RateLimiter::new(Some(10_000_000));
    assert_eq!(limiter.get_limit(), Some(10_000_000));

    // 4. Daemon Service & IPC Dispatches
    let daemon = DaemonService::new().unwrap();
    let ipc_res = daemon.handle_ipc(IpcRequest::AddDownload {
        url: "https://example.com/test.zip".to_string(),
        output: None,
        connections: Some(8),
    });

    match ipc_res {
        IpcResponse::TaskAdded { id } => assert!(!id.is_empty()),
        _ => panic!("Expected TaskAdded response"),
    }

    // 5. Integrity Check
    let mut tmp = NamedTempFile::new().unwrap();
    tmp.write_all(b"Fetchr E2E Pipeline Verification").unwrap();
    tmp.flush().unwrap();

    // SHA-256 of "Fetchr E2E Pipeline Verification"
    let expected = "8409ffc908560ffbc1a58ebfd714d642eb8efeb38cb61ed3e2101cb66b0cf91f";
    let checksum = Checksum::sha256(expected);

    assert!(verify_file(tmp.path(), &checksum).await.is_ok());
}
