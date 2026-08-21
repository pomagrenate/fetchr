use anyhow::Result;
use fetchr_daemon::ipc::{IpcRequest, IpcResponse};
use fetchr_daemon::service::DaemonService;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new("fetchr_daemon=info,fetchr_core=info"))
        .init();

    info!("⚡ Starting Fetchr Daemon Service...");

    let service = DaemonService::new()?;
    let service_clone = service.clone();

    // Spawn queue scheduler background task
    tokio::spawn(async move {
        service_clone.run_scheduler_loop().await;
    });

    let addr = "127.0.0.1:9140";
    let listener = TcpListener::bind(addr).await?;
    info!("IPC Server listening on {}", addr);

    loop {
        let (mut socket, peer) = listener.accept().await?;
        debug_assert!(peer.ip().is_loopback());

        let svc = service.clone();
        tokio::spawn(async move {
            let mut buf = vec![0u8; 64 * 1024];
            match socket.read(&mut buf).await {
                Ok(n) if n > 0 => {
                    if let Ok(req) = serde_json::from_slice::<IpcRequest>(&buf[..n]) {
                        let resp = svc.handle_ipc(req);
                        if let Ok(json) = serde_json::to_vec(&resp) {
                            socket.write_all(&json).await.ok();
                        }
                    } else {
                        let err = IpcResponse::Error {
                            error: "Invalid IPC request format".to_string(),
                        };
                        if let Ok(json) = serde_json::to_vec(&err) {
                            socket.write_all(&json).await.ok();
                        }
                    }
                }
                Err(e) => warn!("Socket read error: {}", e),
                _ => {}
            }
        });
    }
}
