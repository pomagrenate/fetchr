use anyhow::{anyhow, Result};
use fetchr_daemon::ipc::{IpcRequest, IpcResponse};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Debug, Serialize, Deserialize)]
struct ExtensionMessage {
    url: String,
    output: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();

    let mut len_buf = [0u8; 4];
    if stdin.read_exact(&mut len_buf).await.is_err() {
        return Ok(());
    }

    let msg_len = u32::from_ne_bytes(len_buf) as usize;
    if msg_len == 0 || msg_len > 10 * 1024 * 1024 {
        return Err(anyhow!("Invalid message length"));
    }

    let mut msg_buf = vec![0u8; msg_len];
    stdin.read_exact(&mut msg_buf).await?;

    let ext_msg: ExtensionMessage = serde_json::from_slice(&msg_buf)?;

    let ipc_req = IpcRequest::AddDownload {
        url: ext_msg.url,
        output: ext_msg.output,
        connections: None,
    };

    let mut stream = TcpStream::connect("127.0.0.1:9140")
        .await
        .map_err(|_| anyhow!("Could not connect to Fetchr Daemon"))?;

    let req_bytes = serde_json::to_vec(&ipc_req)?;
    stream.write_all(&req_bytes).await?;
    stream.shutdown().await?;

    let mut resp_buf = vec![0u8; 64 * 1024];
    let n = stream.read(&mut resp_buf).await?;
    if n > 0 {
        let resp_json = &resp_buf[..n];
        let resp_len = (resp_json.len() as u32).to_ne_bytes();
        stdout.write_all(&resp_len).await?;
        stdout.write_all(resp_json).await?;
        stdout.flush().await?;
    } else {
        let err_resp = IpcResponse::Error {
            error: "Daemon empty response".to_string(),
        };
        let err_bytes = serde_json::to_vec(&err_resp)?;
        let err_len = (err_bytes.len() as u32).to_ne_bytes();
        stdout.write_all(&err_len).await?;
        stdout.write_all(&err_bytes).await?;
        stdout.flush().await?;
    }

    Ok(())
}
