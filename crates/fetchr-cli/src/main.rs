use std::path::PathBuf;
use anyhow::{anyhow, Result};
use clap::{Parser, Subcommand};
use fetchr_daemon::ipc::{IpcRequest, IpcResponse};
use fetchr_integrity::Checksum;
use indicatif::{ProgressBar, ProgressStyle};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tracing_subscriber::EnvFilter;

use fetchr_core::{DownloadEngine, DownloadEvent, DownloadRequest, DownloadStatus};

/// Fetchr — Blazing-fast, adaptive multi-connection file downloader built in Rust.
#[derive(Parser, Debug)]
#[command(name = "fetchr", version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// URL of the file to download (direct download mode)
    url: Option<String>,

    /// Output filename (optional)
    #[arg(short = 'o', long = "output")]
    output: Option<PathBuf>,

    /// Destination directory
    #[arg(short = 'd', long = "output-dir")]
    output_dir: Option<PathBuf>,

    /// Number of concurrent connection threads (default: 4)
    #[arg(short = 'c', long = "connections", default_value = "4")]
    connections: usize,

    /// Disable dynamic adaptive concurrency scaling
    #[arg(long = "no-adaptive")]
    no_adaptive: bool,

    /// Expected SHA-256 checksum for verification
    #[arg(long = "sha256")]
    sha256: Option<String>,

    /// Expected SHA-512 checksum for verification
    #[arg(long = "sha512")]
    sha512: Option<String>,

    /// Expected MD5 checksum for verification
    #[arg(long = "md5")]
    md5: Option<String>,

    /// Disable resuming interrupted downloads
    #[arg(long = "no-resume")]
    no_resume: bool,

    /// Maximum retries for transient failures
    #[arg(long = "max-retries", default_value = "5")]
    max_retries: u32,

    /// Enable verbose logging
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Enqueue a download task into the background daemon
    Add {
        /// URL to download
        url: String,
        /// Optional output file path
        #[arg(short = 'o', long = "output")]
        output: Option<String>,
        /// Number of parallel connections
        #[arg(short = 'c', long = "connections")]
        connections: Option<usize>,
    },
    /// List all download tasks managed by the background daemon
    List,
    /// Pause a download task by ID
    Pause { id: String },
    /// Resume a paused download task by ID
    Resume { id: String },
}

async fn send_ipc_request(req: &IpcRequest) -> Result<IpcResponse> {
    let mut stream = TcpStream::connect("127.0.0.1:9140")
        .await
        .map_err(|_| anyhow!("Could not connect to Fetchr Daemon at 127.0.0.1:9140. Is the daemon running?"))?;

    let json = serde_json::to_vec(req)?;
    stream.write_all(&json).await?;
    stream.shutdown().await?;

    let mut buf = vec![0u8; 64 * 1024];
    let n = stream.read(&mut buf).await?;
    if n == 0 {
        return Err(anyhow!("Empty response from daemon"));
    }

    let resp: IpcResponse = serde_json::from_slice(&buf[..n])?;
    Ok(resp)
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let env_filter = if cli.verbose {
        EnvFilter::new("fetchr=debug,fetchr_core=debug,fetchr_http=debug,fetchr_storage=debug,fetchr_scheduler=debug")
    } else {
        EnvFilter::new("error")
    };

    tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_target(false)
        .init();

    if let Some(cmd) = cli.command {
        match cmd {
            Commands::Add { url, output, connections } => {
                let req = IpcRequest::AddDownload { url, output, connections };
                match send_ipc_request(&req).await? {
                    IpcResponse::TaskAdded { id } => println!("✅ Enqueued task to daemon (ID: {})", id),
                    IpcResponse::Error { error } => eprintln!("❌ Failed: {}", error),
                    _ => {}
                }
                return Ok(());
            }
            Commands::List => {
                match send_ipc_request(&IpcRequest::ListDownloads).await? {
                    IpcResponse::TaskList { tasks } => {
                        println!("📋 Fetchr Daemon Download Registry ({} tasks):", tasks.len());
                        println!("{:<38} {:<12} {:<12} URL", "TASK ID", "STATUS", "DOWNLOADED");
                        println!("{}", "-".repeat(90));
                        for t in tasks {
                            let total = t.total_bytes.map(|b| format!("{:.2} MB", b as f64 / 1024.0 / 1024.0)).unwrap_or_else(|| "Unknown".to_string());
                            let dl = format!("{:.2} MB / {}", t.downloaded_bytes as f64 / 1024.0 / 1024.0, total);
                            println!("{:<38} {:<12} {:<12} {}", t.id, t.status, dl, t.url);
                        }
                    }
                    IpcResponse::Error { error } => eprintln!("❌ Failed: {}", error),
                    _ => {}
                }
                return Ok(());
            }
            Commands::Pause { id } => {
                match send_ipc_request(&IpcRequest::PauseDownload { id }).await? {
                    IpcResponse::Success { message } => println!("⏸️ {}", message),
                    IpcResponse::Error { error } => eprintln!("❌ Failed: {}", error),
                    _ => {}
                }
                return Ok(());
            }
            Commands::Resume { id } => {
                match send_ipc_request(&IpcRequest::ResumeDownload { id }).await? {
                    IpcResponse::Success { message } => println!("▶️ {}", message),
                    IpcResponse::Error { error } => eprintln!("❌ Failed: {}", error),
                    _ => {}
                }
                return Ok(());
            }
        }
    }

    let url = match cli.url {
        Some(u) => u,
        None => {
            eprintln!("Error: Please specify a URL to download or use a subcommand (add, list, pause, resume).");
            eprintln!("Run `fetchr --help` for usage details.");
            std::process::exit(1);
        }
    };

    println!("⚡ Fetchr Adaptive Download Engine");
    println!("URL: {}", url);

    let checksum = cli
        .sha256
        .map(Checksum::sha256)
        .or_else(|| cli.sha512.map(Checksum::sha512))
        .or_else(|| cli.md5.map(Checksum::md5));

    let request = DownloadRequest {
        url,
        output_file: cli.output,
        output_dir: cli.output_dir,
        allow_resume: !cli.no_resume,
        max_retries: cli.max_retries,
        connections: cli.connections,
        adaptive: !cli.no_adaptive,
        checksum,
    };

    let engine = DownloadEngine::default();

    let pb = ProgressBar::new(0);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({percent}%) {msg}")
            .expect("Invalid progress bar template")
            .progress_chars("█▉▊▋▌▍▎▏  ")
    );

    let pb_clone = pb.clone();

    let result = engine
        .execute(
            request,
            Some(move |event| match event {
                DownloadEvent::StatusChanged { status, .. } => match status {
                    DownloadStatus::Preparing => {
                        pb_clone.set_message("Probing server & preparing...");
                    }
                    DownloadStatus::Downloading => {
                        pb_clone.set_message("Downloading");
                    }
                    DownloadStatus::VerifyingIntegrity => {
                        pb_clone.set_message("🔍 Verifying file checksum...");
                    }
                    DownloadStatus::Retrying {
                        attempt,
                        next_retry_in,
                    } => {
                        pb_clone.set_message(format!(
                            "Retrying (attempt {}) in {:.1}s...",
                            attempt,
                            next_retry_in.as_secs_f64()
                        ));
                    }
                    DownloadStatus::Completed => {
                        pb_clone.set_message("Complete!");
                    }
                    DownloadStatus::Failed(err) => {
                        pb_clone.set_message(format!("Failed: {}", err));
                    }
                    _ => {}
                },
                DownloadEvent::Progress(prog) => {
                    if let Some(total) = prog.total_bytes {
                        pb_clone.set_length(total);
                    }
                    pb_clone.set_position(prog.downloaded_bytes);

                    let speed_mb = (prog.current_speed_bps as f64) / (1024.0 * 1024.0);
                    let eta_str = prog
                        .eta
                        .map(|d| format!("ETA {:02}:{:02}", d.as_secs() / 60, d.as_secs() % 60))
                        .unwrap_or_else(|| "ETA --:--".to_string());

                    pb_clone.set_message(format!(
                        "{:.2} MB/s | {} | Connections: {}",
                        speed_mb, eta_str, prog.active_connections
                    ));
                }
                DownloadEvent::Completed {
                    final_path,
                    total_bytes,
                    ..
                } => {
                    pb_clone.finish_with_message(format!(
                        "Finished! Saved to {} ({:.2} MB)",
                        final_path.display(),
                        (total_bytes as f64) / (1024.0 * 1024.0)
                    ));
                }
                DownloadEvent::Failed { error, .. } => {
                    pb_clone.abandon_with_message(format!("Download failed: {}", error));
                }
            }),
        )
        .await;

    match result {
        Ok(path) => {
            println!("\n✅ Download completed successfully: {}", path.display());
            Ok(())
        }
        Err(e) => {
            eprintln!("\n❌ Download failed: {}", e);
            std::process::exit(1);
        }
    }
}
