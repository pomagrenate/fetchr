# Fetchr

<p align="center">
  <strong>Blazing-fast, adaptive file downloads built in Rust.</strong>
</p>

<p align="center">
  <em>Maximize your available bandwidth. Resume interrupted downloads. Download smarter.</em>
</p>

<p align="center">
  <a href="#features">Features</a> •
  <a href="#benchmarks">Benchmarks</a> •
  <a href="#installation">Installation</a> •
  <a href="#usage">Usage</a> •
  <a href="#architecture">Architecture</a> •
  <a href="#roadmap">Roadmap</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/built%20with-Rust-orange?style=flat-square&logo=rust" alt="Built with Rust">
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-informational?style=flat-square" alt="Platforms">
  <img src="https://img.shields.io/badge/status-Early%20Development-yellow?style=flat-square" alt="Project Status">
  <img src="https://img.shields.io/badge/license-MIT-green?style=flat-square" alt="MIT License">
</p>

---

## Why Fetchr?

Modern browsers are excellent at downloading files, but downloading a large file is still fundamentally constrained by how the server, network connection, and client cooperate.

A single download connection may leave available bandwidth unused.

Fetchr approaches the problem from a systems-engineering perspective.

Instead of simply creating another graphical download manager, Fetchr is designed as a **high-performance download engine** that intelligently manages network connections, byte ranges, retries, disk I/O, and interrupted transfers.

```text
                    ┌─────────────────────┐
                    │       Fetchr         │
                    │  Download Engine     │
                    └──────────┬──────────┘
                               │
          ┌────────────────────┼────────────────────┐
          │                    │                    │
          ▼                    ▼                    ▼
   Parallel Ranges       Adaptive Scheduler      Resume
          │                    │                    │
          └────────────────────┼────────────────────┘
                               │
                               ▼
                         HTTP / HTTPS
                               │
                               ▼
                            Server
```

The goal is simple:

> **Make downloads use the bandwidth you already have.**

Fetchr is written entirely in Rust and designed to provide a lightweight, reliable, cross-platform foundation for CLI tools, desktop applications, browser integrations, and other software that needs fast file transfers.

---

## Features

### ⚡ Adaptive Parallel Downloads

Fetchr can split supported files into multiple byte ranges and download them concurrently.

```text
                File
 ┌───────────────────────────────────────────┐
 │                                           │
 ├──────────────┬──────────────┬─────────────┤
 │   Chunk 1    │   Chunk 2    │   Chunk 3   │
 └──────────────┴──────────────┴─────────────┘
        │               │              │
        ▼               ▼              ▼
   Connection 1    Connection 2   Connection 3
        │               │              │
        └───────────────┼──────────────┘
                        ▼
                  File Reassembly
```

The engine is designed to adapt the number and distribution of connections according to observed download performance rather than blindly creating as many connections as possible.

---

### 🚀 High-Performance Rust Core

Fetchr is built around Rust's strengths:

* Native machine code
* Predictable resource usage
* Memory safety
* Efficient asynchronous I/O
* Multithreaded execution
* Low runtime overhead
* Cross-platform native binaries

The project deliberately focuses on the performance-critical path instead of building a heavy runtime around the downloader.

---

### 🔄 Interrupted Download Recovery

Network connections fail.

Machines sleep.

Wi-Fi disappears.

Servers reset connections.

Fetchr is designed to recover without throwing away completed work.

```text
Download
██████████████████░░░░░░░░
                   ↑
                 failure

Restart Fetchr

Download
██████████████████░░░░░░░░
                   ↑
                  resume
```

Completed byte ranges can be persisted and reused when a download is resumed.

---

### 📦 Large File Support

Fetchr is designed for large downloads such as:

* ISO images
* Archives
* Videos
* Disk images
* Software installers
* Game files
* Dataset files
* Backup archives
* Large binary artifacts

The engine is designed around streaming data directly to disk instead of requiring the complete file to fit into memory.

---

### 🔁 Automatic Retry

Transient failures should not destroy an entire download.

Fetchr can retry failed connections and individual download ranges while preserving completed work.

```text
Chunk 01  ✓
Chunk 02  ✓
Chunk 03  ✗ → retry
Chunk 04  ✓
Chunk 05  ✓
```

Only the failed work needs to be recovered.

---

### 🧩 HTTP Range Requests

When the server supports byte-range requests, Fetchr can use HTTP ranges to parallelize large file downloads.

```http
Range: bytes=0-10485759
Range: bytes=10485760-20971519
Range: bytes=20971520-31457279
```

When range-based downloading is unavailable, Fetchr can fall back to a standard sequential transfer.

---

### 💾 Low Memory Usage

Fetchr is designed as a streaming download engine.

It does not need to load an entire multi-gigabyte file into memory before writing it to disk.

```text
Network
   │
   ▼
Buffer
   │
   ▼
Disk
```

This makes the architecture suitable for large files and machines with limited memory.

---

### 📊 Real-Time Progress

Fetchr exposes download progress including:

* Current speed
* Average speed
* Downloaded bytes
* Total bytes
* Remaining bytes
* Estimated time remaining
* Active connections
* Completed ranges
* Retry state

Example:

```text
Fetching ubuntu.iso

██████████████████████░░░░░░░░░░

Downloaded : 3.82 GB / 5.21 GB
Progress   : 73.3%
Speed      : 118.4 MB/s
ETA        : 00:12
Connections: 8
```

---

### 🌐 Cross-Platform

Fetchr targets modern desktop operating systems:

* Windows
* macOS
* Linux

Pre-built binaries are planned for each supported platform so users do not need to install the Rust toolchain to use Fetchr.

---

## Benchmarks

Performance is not a marketing slogan.

It is something that should be measured.

Fetchr benchmarks are designed to compare equivalent downloads under controlled conditions:

```text
Same machine
Same network
Same server
Same file
Same protocol
Same test conditions
```

Example benchmark format:

| Connections | Throughput |
| ----------: | ---------: |
|           1 |    41 MB/s |
|           2 |    61 MB/s |
|           4 |    83 MB/s |
|           8 |    96 MB/s |
|          16 |    98 MB/s |
|          32 |    98 MB/s |

The purpose is not to artificially produce the largest possible multiplier.

The goal is to determine where additional concurrency stops producing meaningful gains.

> **Fetchr optimizes for bandwidth utilization, not benchmark theater.**

All published benchmarks should include reproducible test conditions and methodology.

---

## Installation

### Windows

Download the latest Windows binary from GitHub Releases.

```powershell
fetchr.exe https://example.com/file.zip
```

### macOS

Install Fetchr using the distributed binary or package manager.

```bash
fetchr https://example.com/file.zip
```

### Linux

Download the appropriate binary for your architecture.

```bash
./fetchr https://example.com/file.zip
```

### Build from Source

Fetchr requires a stable Rust toolchain.

```bash
git clone https://github.com/pomagrenate/fetchr.git
cd fetchr

# Build release binaries
cargo build --release
```

---

## How to Run & Download Files

### 🖥️ Option 1: Desktop Application UI Dashboard

Fetchr includes a modern responsive desktop dashboard (`fetchr-desktop`) with real-time speed graphs and chunk visualizations.

1. **Start the Background Daemon Service**:
   ```bash
   cargo run -p fetchr-daemon
   # or running precompiled: ./target/release/fetchr-daemon
   ```

2. **Start the Desktop UI Dashboard**:
   ```bash
   cargo run -p fetchr-desktop
   # or running precompiled: ./target/release/fetchr-desktop
   ```

3. **Open the Dashboard in your Browser**:
   Navigate to **`http://127.0.0.1:9141`**

4. **Add & Manage Downloads in UI**:
   - Click the **+ New Download** button.
   - Enter your file download URL (e.g. `https://example.com/archive.zip`), optional filename, and connection count.
   - Click **Start Download**.
   - Monitor real-time throughput on the canvas graph and manage tasks (`Pause`, `Resume`, `Cancel`).

---

### 💻 Option 2: Command Line Interface (CLI)

#### Direct Standalone Download
```bash
cargo run -p fetchr-cli -- https://example.com/file.zip
```

#### Specify Output Filename & Parallel Connections
```bash
cargo run -p fetchr-cli -- https://example.com/ubuntu.iso -o ubuntu.iso -c 8
```

#### Manage Downloads via Background Daemon (IPC Mode)
```bash
# Add task to background queue
cargo run -p fetchr-cli -- add https://example.com/large-archive.zip

# List all queued/active daemon tasks
cargo run -p fetchr-cli -- list

# Pause or Resume tasks by ID
cargo run -p fetchr-cli -- pause <TASK_ID>
cargo run -p fetchr-cli -- resume <TASK_ID>
```

---

## Architecture

Fetchr is designed as a layered download system rather than a monolithic application.

```text
┌─────────────────────────────────────────────────────┐
│                    Applications                     │
│                                                     │
│       CLI       Desktop       Browser Extension     │
└────────────────────────┬────────────────────────────┘
                         │
                         ▼
┌─────────────────────────────────────────────────────┐
│                  Fetchr Daemon / API                │
│                                                     │
│       Job Management • Queue • Persistence          │
└────────────────────────┬────────────────────────────┘
                         │
                         ▼
┌─────────────────────────────────────────────────────┐
│                  Download Engine                    │
│                                                     │
│  HTTP Client                                        │
│  Connection Pool                                    │
│  Range Scheduler                                    │
│  Retry Manager                                      │
│  Progress Tracker                                   │
│  Integrity Verification                             │
│  Disk Writer                                        │
└────────────────────────┬────────────────────────────┘
                         │
                         ▼
                  HTTP / HTTPS
                         │
                         ▼
                      Internet
```

### Core Components

#### Download Engine

Responsible for the actual transfer of data.

#### Connection Manager

Maintains and coordinates active network connections.

#### Range Scheduler

Splits supported files into byte ranges and schedules work across connections.

#### Retry Manager

Handles transient connection failures without restarting completed work.

#### Persistence Layer

Stores download metadata required for recovery and resume.

#### Disk Writer

Streams downloaded data to disk while minimizing unnecessary memory usage.

#### Integrity Layer

Verifies downloaded content using available metadata and checksums.

---

## Adaptive Download Scheduling

The core idea behind Fetchr is that concurrency should be **adaptive**.

A static configuration such as:

```text
Always use 32 connections
```

is not optimal for every server or network.

Instead, Fetchr can observe:

```text
Connection performance
        │
        ▼
Throughput
        │
        ▼
Scheduler
        │
        ├── increase concurrency
        ├── maintain concurrency
        └── reduce concurrency
```

Conceptually:

```text
Start
  │
  ▼
4 connections
  │
  ▼
Measure throughput
  │
  ├── improving ──────► increase
  │
  └── degrading ──────► decrease
  │
  ▼
Find efficient operating point
```

The objective is not maximum connection count.

The objective is **maximum useful throughput with minimum unnecessary overhead**.

---

## Browser Integration

Fetchr is designed to eventually work directly with modern browsers.

The intended architecture is:

```text
┌─────────────────────┐
│       Browser       │
│                     │
│ Chrome / Firefox /  │
│ Edge / other        │
└──────────┬──────────┘
           │
           │ URL / Headers / Metadata
           ▼
┌─────────────────────┐
│ Browser Extension   │
└──────────┬──────────┘
           │
           ▼
┌─────────────────────┐
│   Fetchr Daemon     │
└──────────┬──────────┘
           │
           ▼
┌─────────────────────┐
│  Fetchr Engine      │
└──────────┬──────────┘
           │
           ▼
          Disk
```

This allows Fetchr to become a native download backend rather than requiring users to manually copy URLs into a separate application.

---

## Why Rust?

Fetchr is intentionally written in Rust.

The download engine sits directly on the performance-critical path between:

```text
Network → CPU → Memory → Disk
```

Rust provides the properties needed for this type of software:

* Memory safety without garbage collection
* Native execution
* Efficient concurrency
* Strong type safety
* Predictable resource management
* Excellent cross-platform support
* Small standalone binaries
* Low runtime overhead

The objective is not to use Rust simply because Rust is fast.

The objective is to use Rust where **systems-level performance and reliability directly affect the user experience**.

---

## Design Principles

Fetchr follows a few simple principles.

### 1. Performance Must Be Measurable

Every major optimization should have a benchmark.

### 2. Reliability Over Raw Speed

A faster download that corrupts files is useless.

### 3. Adaptive Over Hard-Coded

The engine should respond to actual network conditions instead of assuming one configuration works everywhere.

### 4. Zero-Friction Distribution

Users should be able to download and run Fetchr without installing a development environment.

### 5. Small Core, Many Interfaces

The download engine should remain independent from the UI.

```text
                 Fetchr Core
                     │
       ┌─────────────┼─────────────┐
       ▼             ▼             ▼
      CLI          Daemon       Library
       │             │             │
       ▼             ▼             ▼
   Terminal       Desktop       External Apps
```

### 6. Transparent Engineering

Benchmarks, architecture decisions, limitations, and trade-offs should be documented openly.

---

## Roadmap

### Phase 1 — Core Engine

* [ ] HTTP/HTTPS downloads
* [ ] Streaming file writes
* [ ] Progress reporting
* [ ] File naming
* [ ] Redirect handling
* [ ] Basic retry handling
* [ ] Resume support

### Phase 2 — High-Performance Engine

* [ ] HTTP Range support
* [ ] Parallel downloads
* [ ] Connection pooling
* [ ] Adaptive scheduler
* [ ] Chunk management
* [ ] Persistent download state
* [ ] Integrity verification
* [ ] Comprehensive benchmarks

### Phase 3 — Download Manager

* [ ] Download queue
* [ ] Pause / resume
* [ ] Cancel / retry
* [ ] Bandwidth limits
* [ ] Concurrent job limits
* [ ] Persistent job history

### Phase 4 — Browser Integration

* [ ] Chrome extension
* [ ] Firefox extension
* [ ] Edge extension
* [ ] Local daemon
* [ ] Native messaging
* [ ] Automatic download interception

### Phase 5 — Desktop Application

* [ ] Windows
* [ ] macOS
* [ ] Linux
* [ ] Download dashboard
* [ ] Real-time performance graphs
* [ ] Queue management
* [ ] Connection visualization

### Phase 6 — Developer Platform

* [ ] Public library API
* [ ] Local RPC API
* [ ] Integration documentation
* [ ] SDK examples
* [ ] Embeddable download engine

---

## Project Structure

```text
fetchr/
├── crates/
│   ├── fetchr-core/
│   ├── fetchr-http/
│   ├── fetchr-scheduler/
│   ├── fetchr-storage/
│   ├── fetchr-integrity/
│   ├── fetchr-daemon/
│   └── fetchr-cli/
│
├── browser/
│   ├── chrome/
│   ├── firefox/
│   └── shared/
│
├── desktop/
│
├── benchmarks/
│
├── tests/
│
├── docs/
│
├── Cargo.toml
├── LICENSE
└── README.md
```

---

## Supported Download Types

Fetchr focuses on direct HTTP/HTTPS file downloads.

Typical use cases include:

```text
.iso
.zip
.tar
.tar.gz
.7z
.exe
.msi
.dmg
.pkg
.mp4
.mkv
.pdf
.bin
.img
```

Fetchr does not attempt to become a universal media downloader or bypass protected streaming platforms.

The initial goal is simple:

> **Download files that are directly available over HTTP or HTTPS, as efficiently and reliably as possible.**

---

## Performance Philosophy

Fetchr does not promise impossible speedups.

Network throughput is ultimately constrained by factors such as:

```text
Server bandwidth
      +
Network path
      +
Protocol behavior
      +
Server connection limits
      +
Client scheduling
      +
Disk performance
```

Fetchr focuses on the portion that the client can actually control.

That means:

* Efficient connection management
* Parallel range requests when supported
* Adaptive scheduling
* Minimal unnecessary buffering
* Efficient disk streaming
* Intelligent retry behavior
* Accurate progress tracking

The result should be **better utilization of available bandwidth**, not artificial benchmark numbers.

---

## Contributing

Contributions are welcome.

Before opening a pull request, please:

1. Read the contribution guidelines.
2. Explain the problem being solved.
3. Include tests where appropriate.
4. Include benchmarks for performance-sensitive changes.
5. Document important architectural decisions.
6. Avoid optimizations without reproducible measurements.

For performance changes, please include:

```text
Before
After
Environment
Dataset / File
Network Conditions
Benchmark Method
```

Performance claims should always be reproducible.

---

## License

Fetchr is released under the MIT License.

See [`LICENSE`](LICENSE) for details.

---

## Star the Project

If Fetchr helps you download large files faster, saves bandwidth, or you simply find the engineering interesting, consider giving the project a ⭐ on GitHub.

It helps the project reach more developers and continue evolving.

---

<p align="center">
  <strong>Fetchr</strong>
  <br>
  <em>Download at the speed your connection deserves.</em>
</p>
