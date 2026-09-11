use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Result};
use bytes::Bytes;
use clap::Parser;
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use http_body_util::Full;
use lazy_static::lazy_static;
use rand::Rng;
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tracing::{error, info, warn};

/// Local mock HTTP server for deterministic benchmark testing
#[derive(Parser, Debug)]
#[command(name = "fetchr-mock-server", version, about, long_about = None)]
struct Cli {
    /// Bind address (default: 127.0.0.1:8080)
    #[arg(short = 'b', long = "bind", default_value = "127.0.0.1:8080")]
    bind: SocketAddr,

    /// Enable Range request support
    #[arg(long = "enable-range", default_value_t = true)]
    enable_range: bool,

    /// Simulate latency per chunk in milliseconds
    #[arg(long = "latency-ms", default_value_t = 0)]
    latency_ms: u64,

    /// Simulate packet loss rate (0.0 - 1.0)
    #[arg(long = "loss-rate", default_value_t = 0.0)]
    loss_rate: f64,

    /// Simulate per-connection throughput limit in MB/s (0.0 = unlimited)
    #[arg(long = "stream-limit-mbps", default_value_t = 0.0)]
    stream_limit_mbps: f64,
}

lazy_static! {
    static ref SERVER_CONFIG: Arc<RwLock<ServerConfig>> = Arc::new(RwLock::new(ServerConfig::default()));
    static ref TEST_FILES: Arc<RwLock<HashMap<String, Vec<u8>>>> = Arc::new(RwLock::new(HashMap::new()));
}

#[derive(Clone, Debug, serde::Serialize)]
struct ServerConfig {
    enable_range: bool,
    latency_ms: u64,
    loss_rate: f64,
    stream_limit_mbps: f64,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            enable_range: true,
            latency_ms: 0,
            loss_rate: 0.0,
            stream_limit_mbps: 0.0,
        }
    }
}

async fn init_test_files() {
    let mut files = TEST_FILES.write().await;
    
    // Pre-generate smaller test files for benchmarking
    files.insert("10MB.bin".to_string(), generate_test_data(10 * 1024 * 1024));
    files.insert("100MB.bin".to_string(), generate_test_data(100 * 1024 * 1024));
    
    // For larger files, we'll use a smaller version for the demo
    files.insert("1GB.bin".to_string(), generate_test_data(200 * 1024 * 1024)); // 200MB for demo
    files.insert("5GB.bin".to_string(), generate_test_data(200 * 1024 * 1024)); // 200MB for demo
    
    // Small files for batch ingestion test
    for i in 0..100 {
        let size = if i < 50 { 10 * 1024 } else { 500 * 1024 }; // 10KB or 500KB
        files.insert(format!("small_{:04}.bin", i), generate_test_data(size));
    }
}

fn generate_test_data(size: usize) -> Vec<u8> {
    let mut rng = rand::thread_rng();
    (0..size).map(|_| rng.gen()).collect()
}

async fn handle_request(req: Request<Incoming>) -> Result<Response<Full<Bytes>>> {
    let config = SERVER_CONFIG.read().await.clone();
    
    // Simulate packet loss
    if config.loss_rate > 0.0 {
        let mut rng = rand::thread_rng();
        if rng.gen_bool(config.loss_rate) {
            warn!("Simulating packet loss for request");
            return Ok(Response::builder()
                .status(StatusCode::SERVICE_UNAVAILABLE)
                .body(Full::new(Bytes::from("Service Unavailable")))?);
        }
    }

    let path = req.uri().path().to_string();
    let method = req.method().clone();

    match (method, path.as_str()) {
        (Method::GET, path) if path.starts_with("/files/") => {
            let filename = path.strip_prefix("/files/").unwrap_or("");
            let files = TEST_FILES.read().await;
            
            if let Some(data) = files.get(filename).cloned() {
                drop(files); // Release lock before await
                handle_file_download(filename, &data, req, &config).await
            } else {
                Ok(Response::builder()
                    .status(StatusCode::NOT_FOUND)
                    .body(Full::new(Bytes::from("Not Found")))?)
            }
        }
        (Method::GET, "/health") => {
            Ok(Response::builder()
                .status(StatusCode::OK)
                .body(Full::new(Bytes::from("OK")))?)
        }
        (Method::GET, "/config") => {
            let config_json = serde_json::to_string_pretty(&config)?;
            Ok(Response::builder()
                .status(StatusCode::OK)
                .header("content-type", "application/json")
                .body(Full::new(Bytes::from(config_json)))?)
        }
        _ => Ok(Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Full::new(Bytes::from("Not Found")))?)
    }
}

async fn handle_file_download(
    filename: &str,
    data: &[u8],
    req: Request<Incoming>,
    config: &ServerConfig,
) -> Result<Response<Full<Bytes>>> {
    let range_header = req.headers().get("range");
    let file_size = data.len() as u64;
    
    if let Some(range_value) = range_header {
        if !config.enable_range {
            return Ok(Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Full::new(Bytes::from("Range requests disabled")))?);
        }

        let range_str = range_value.to_str().map_err(|_| anyhow!("Invalid range header"))?;
        let (start, end) = parse_range_header(range_str, file_size)?;
        
        let data_slice = &data[start as usize..=end as usize];
        let content_range = format!("bytes {}-{}/{}", start, end, file_size);
        
        info!("Serving range: {} ({})", content_range, filename);
        
        // Apply latency if configured
        if config.latency_ms > 0 {
            tokio::time::sleep(Duration::from_millis(config.latency_ms)).await;
        }

        // Apply per-stream bandwidth rate limiting simulation if configured
        if config.stream_limit_mbps > 0.0 {
            let bytes = data_slice.len() as f64;
            let transfer_dur = Duration::from_secs_f64(bytes / (config.stream_limit_mbps * 1024.0 * 1024.0));
            tokio::time::sleep(transfer_dur).await;
        }
        
        Ok(Response::builder()
            .status(StatusCode::PARTIAL_CONTENT)
            .header("content-type", "application/octet-stream")
            .header("content-range", content_range)
            .header("accept-ranges", "bytes")
            .header("content-length", data_slice.len())
            .body(Full::new(Bytes::copy_from_slice(data_slice)))?)
    } else {
        info!("Serving full file: {} ({} bytes)", filename, file_size);
        
        // Apply latency if configured
        if config.latency_ms > 0 {
            tokio::time::sleep(Duration::from_millis(config.latency_ms)).await;
        }

        // Apply per-stream bandwidth rate limiting simulation if configured
        if config.stream_limit_mbps > 0.0 {
            let bytes = file_size as f64;
            let transfer_dur = Duration::from_secs_f64(bytes / (config.stream_limit_mbps * 1024.0 * 1024.0));
            tokio::time::sleep(transfer_dur).await;
        }
        
        Ok(Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "application/octet-stream")
            .header("accept-ranges", if config.enable_range { "bytes" } else { "none" })
            .header("content-length", file_size)
            .body(Full::new(Bytes::copy_from_slice(data)))?)
    }
}

fn parse_range_header(range_str: &str, file_size: u64) -> Result<(u64, u64)> {
    let range_str = range_str.strip_prefix("bytes=").ok_or_else(|| anyhow!("Invalid range format"))?;
    
    let parts: Vec<&str> = range_str.split('-').collect();
    if parts.len() != 2 {
        return Err(anyhow!("Invalid range format"));
    }

    let start: u64 = parts[0].parse().map_err(|_| anyhow!("Invalid start byte"))?;
    let end: u64 = if parts[1].is_empty() {
        file_size.saturating_sub(1)
    } else {
        parts[1].parse().map_err(|_| anyhow!("Invalid end byte"))?
    };

    if file_size == 0 || start >= file_size || start > end {
        return Err(anyhow!("Invalid range"));
    }

    let end = end.min(file_size - 1);
    Ok((start, end))
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    // Initialize test files
    init_test_files().await;

    // Update server config from CLI args
    {
        let mut config = SERVER_CONFIG.write().await;
        config.enable_range = cli.enable_range;
        config.latency_ms = cli.latency_ms;
        config.loss_rate = cli.loss_rate;
        config.stream_limit_mbps = cli.stream_limit_mbps;
    }

    let listener = TcpListener::bind(cli.bind).await?;
    
    info!("Mock server listening on {}", cli.bind);
    info!("Config: {:?}", *SERVER_CONFIG.read().await);

    loop {
        let (stream, addr) = listener.accept().await?;
        
        tokio::spawn(async move {
            let io = TokioIo::new(stream);
            
            if let Err(err) = http1::Builder::new()
                .serve_connection(io, service_fn(handle_request))
                .await
            {
                error!("Error serving connection from {}: {}", addr, err);
            }
        });
    }
}
