use anyhow::{anyhow, Result};
use fetchr_daemon::ipc::{IpcRequest, IpcResponse};
use serde::Deserialize;
use std::process::Command;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tracing::info;
use tracing_subscriber::EnvFilter;

const UI_INDEX: &str = include_str!("../ui/index.html");
const UI_STYLE: &str = include_str!("../ui/style.css");
const UI_APP: &str = include_str!("../ui/app.js");

#[derive(Deserialize)]
struct AddTaskBody {
    url: String,
    output: Option<String>,
    connections: Option<usize>,
}

async fn send_ipc_request(req: &IpcRequest) -> Result<IpcResponse> {
    let mut stream = TcpStream::connect("127.0.0.1:9140")
        .await
        .map_err(|_| anyhow!("Daemon unreachable"))?;

    let json = serde_json::to_vec(req)?;
    stream.write_all(&json).await?;
    stream.shutdown().await?;

    let mut buf = vec![0u8; 64 * 1024];
    let n = stream.read(&mut buf).await?;
    if n == 0 {
        return Err(anyhow!("Empty IPC response"));
    }

    let resp: IpcResponse = serde_json::from_slice(&buf[..n])?;
    Ok(resp)
}

fn launch_native_os_window(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd")
            .args(["/c", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open")
            .arg(url)
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open")
            .arg(url)
            .spawn();
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new("fetchr_desktop=info"))
        .init();

    info!("🖥️ Starting Fetchr Desktop Native Application...");

    let addr = "127.0.0.1:9141";
    let listener = TcpListener::bind(addr).await?;
    let app_url = format!("http://{}", addr);

    info!("Launching native OS application window at {}", app_url);
    launch_native_os_window(&app_url);

    loop {
        let (mut socket, _) = listener.accept().await?;
        tokio::spawn(async move {
            let mut buf = vec![0u8; 8192];
            if let Ok(n) = socket.read(&mut buf).await {
                if n == 0 {
                    return;
                }
                let req_str = String::from_utf8_lossy(&buf[..n]);
                let first_line = req_str.lines().next().unwrap_or("");

                if first_line.starts_with("GET / ") || first_line.starts_with("GET /index.html") {
                    send_http_response(&mut socket, "text/html", UI_INDEX).await;
                } else if first_line.starts_with("GET /style.css") {
                    send_http_response(&mut socket, "text/css", UI_STYLE).await;
                } else if first_line.starts_with("GET /app.js") {
                    send_http_response(&mut socket, "application/javascript", UI_APP).await;
                } else if first_line.starts_with("GET /api/tasks") {
                    match send_ipc_request(&IpcRequest::ListDownloads).await {
                        Ok(IpcResponse::TaskList { tasks }) => {
                            if let Ok(json) = serde_json::to_string(&tasks) {
                                send_http_response(&mut socket, "application/json", &json).await;
                            }
                        }
                        _ => send_http_response(&mut socket, "application/json", "[]").await,
                    }
                } else if first_line.starts_with("POST /api/tasks") {
                    let body = req_str.split("\r\n\r\n").nth(1).unwrap_or("");
                    if let Ok(task_body) = serde_json::from_str::<AddTaskBody>(body) {
                        let ipc_req = IpcRequest::AddDownload {
                            url: task_body.url,
                            output: task_body.output,
                            connections: task_body.connections,
                        };
                        send_ipc_request(&ipc_req).await.ok();
                        send_http_response(&mut socket, "application/json", "{\"status\":\"ok\"}").await;
                    } else {
                        send_http_response(&mut socket, "application/json", "{\"error\":\"invalid json\"}").await;
                    }
                } else {
                    send_http_response(&mut socket, "text/plain", "404 Not Found").await;
                }
            }
        });
    }
}

async fn send_http_response(socket: &mut TcpStream, content_type: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}; charset=utf-8\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n{}",
        content_type,
        body.len(),
        body
    );
    socket.write_all(response.as_bytes()).await.ok();
}
