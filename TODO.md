# Fetchr — TODO

> Master implementation checklist for Fetchr.
>
> **Architecture principle:** Rust Core first. UI and integrations are consumers of the Core.
>
> **Primary goal:** Build a reliable, high-performance HTTP/HTTPS download engine that can be distributed as a Rust library, CLI, daemon, and Tauri desktop application.

---

# 0. Product Direction

* [x] Keep `fetchr-core` completely independent from Tauri
* [x] Keep download logic completely independent from UI
* [x] Make the Rust Core usable as a standalone Cargo dependency
* [x] Make CLI and Desktop consume the same Core APIs
* [x] Avoid duplicating download logic between CLI and Desktop
* [x] Design public APIs carefully before publishing to crates.io
* [x] Keep the Core usable by future browser integrations
* [x] Preserve cross-platform support: Windows / macOS / Linux

Target architecture:

```text
                         Fetchr
                           │
             ┌─────────────┴─────────────┐
             │                           │
       Rust Core Platform          Application Layer
             │                           │
     ┌───────┼────────┐          ┌───────┼────────┐
     │       │        │          │       │        │
    CLI    Daemon   Library    Tauri   Browser  External
     │       │        │        │       │        │
     └───────┴────────┘        └───────┴────────┘
             │
          crates.io
```

---

# 1. Repository Foundation

## Workspace

* [x] Convert repository into a Cargo workspace
* [x] Create root `Cargo.toml`
* [x] Define workspace dependency management
* [x] Define common Rust edition
* [x] Define common lint configuration
* [x] Define common formatting rules
* [x] Add `rustfmt.toml`
* [x] Add `clippy` configuration
* [x] Define minimum supported Rust version (MSRV)
* [x] Add CI for `cargo check`
* [x] Add CI for `cargo test`
* [x] Add CI for `cargo clippy`
* [x] Add CI for `cargo fmt --check`

## Repository Structure

```text
fetchr/
├── crates/
│   ├── fetchr-core/
│   ├── fetchr-http/
│   ├── fetchr-scheduler/
│   ├── fetchr-storage/
│   ├── fetchr-integrity/
│   ├── fetchr-daemon/
│   ├── fetchr-cli/
│   └── fetchr-api/
│
├── desktop/
│   └── fetchr-desktop/
│
├── browser/
│   ├── chrome/
│   ├── firefox/
│   └── shared/
│
├── benchmarks/
├── tests/
├── docs/
│
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
└── TODO.md
```

---

# 2. Core Domain Model

Before implementing networking, define the domain model.

## Download Job

* [x] Define `DownloadId`
* [x] Define `DownloadJob`
* [x] Define `DownloadRequest`
* [x] Define `DownloadDestination`
* [x] Define `DownloadStatus`
* [x] Define `DownloadProgress`
* [x] Define `DownloadStatistics`
* [x] Define `DownloadError`
* [x] Define `DownloadEvent`

Suggested states:

```text
Queued
  │
  ▼
Preparing
  │
  ▼
Downloading
  │
  ├── Paused
  │
  ├── Retrying
  │
  ├── Failed
  │
  ▼
Verifying
  │
  ▼
Completed
```

* [ ] Define explicit state transitions
* [ ] Prevent invalid state transitions
* [ ] Make state transitions testable
* [ ] Avoid UI-specific state inside the Core

---

# 3. `fetchr-core`

The Core is the most important part of the project.

It must contain the download abstraction and orchestration logic without depending on Tauri.

## Core API

* [ ] Define `Downloader`
* [ ] Define `DownloadManager`
* [ ] Define `DownloadHandle`
* [ ] Define cancellation mechanism
* [ ] Define pause mechanism
* [ ] Define resume mechanism
* [ ] Define event subscription mechanism
* [ ] Define progress reporting mechanism
* [ ] Define configuration object
* [ ] Define concurrency configuration
* [ ] Define retry configuration
* [ ] Define bandwidth configuration

## Core Requirements

* [ ] Async-first API
* [ ] Thread-safe where required
* [ ] Cancellation-safe
* [ ] No UI dependencies
* [ ] No Tauri dependencies
* [ ] No CLI dependencies
* [ ] No browser-specific dependencies
* [ ] No global mutable state unless absolutely necessary

---

# 4. `fetchr-http`

Build the HTTP transport layer.

## HTTP Client

* [ ] Implement HTTP client
* [ ] Support HTTP
* [ ] Support HTTPS
* [ ] Handle redirects
* [ ] Handle response headers
* [ ] Handle content length
* [ ] Handle chunked responses
* [ ] Handle connection failures
* [ ] Handle timeout configuration
* [ ] Handle request cancellation

## HTTP Metadata

* [ ] Detect `Content-Length`
* [ ] Detect `Content-Range`
* [ ] Detect `Accept-Ranges`
* [ ] Detect `Content-Type`
* [ ] Detect filename from headers
* [ ] Detect filename from URL

## HTTP Range

* [ ] Implement Range request
* [ ] Validate `206 Partial Content`
* [ ] Validate returned range
* [ ] Detect servers that do not support ranges
* [ ] Gracefully fall back to sequential download
* [ ] Handle incorrect/missing range responses

---

# 5. File Download Pipeline

Implement the basic sequential downloader before parallelism.

```text
URL
 │
 ▼
HTTP Request
 │
 ▼
Response Stream
 │
 ▼
Buffer
 │
 ▼
Disk Writer
 │
 ▼
Downloaded File
```

* [ ] Open destination file
* [ ] Stream response body
* [ ] Avoid loading entire file into memory
* [ ] Use bounded buffers
* [ ] Track downloaded bytes
* [ ] Track total bytes
* [ ] Calculate percentage
* [ ] Calculate speed
* [ ] Calculate average speed
* [ ] Calculate ETA
* [ ] Flush data correctly
* [ ] Handle disk write failures
* [ ] Handle insufficient disk space where detectable

---

# 6. File Naming

* [ ] Extract filename from URL
* [ ] Extract filename from `Content-Disposition`
* [ ] Define filename priority rules
* [ ] Sanitize filenames
* [ ] Handle missing filename
* [ ] Handle duplicate filenames
* [ ] Generate safe fallback filenames
* [ ] Support explicit output filename
* [ ] Support output directory

---

# 7. Retry System

Retries must operate at the smallest useful unit.

## Basic Retry

* [ ] Define retryable errors
* [ ] Define non-retryable errors
* [ ] Configure maximum retries
* [ ] Implement retry delay
* [ ] Implement exponential backoff
* [ ] Add jitter
* [ ] Reset retry state after successful progress

## Range Retry

* [ ] Retry individual failed ranges
* [ ] Preserve completed ranges
* [ ] Avoid restarting entire downloads
* [ ] Track retry count per range
* [ ] Emit retry events

---

# 8. Persistent Download State

The resume system is a major Fetchr feature.

## Metadata

* [ ] Define persistent download metadata format
* [ ] Store download URL
* [ ] Store destination
* [ ] Store total size
* [ ] Store completed ranges
* [ ] Store active configuration
* [ ] Store file identity information
* [ ] Store timestamps
* [ ] Store download state

## Recovery

* [ ] Detect interrupted downloads
* [ ] Load previous state
* [ ] Validate metadata
* [ ] Validate destination file
* [ ] Detect changed remote resource where possible
* [ ] Resume completed ranges
* [ ] Re-download invalid ranges
* [ ] Recover after application crash
* [ ] Recover after machine restart

---

# 9. Parallel Range Downloader

Only implement after sequential downloading and resume are reliable.

## Chunk Model

* [ ] Define `DownloadRange`
* [ ] Define range offset
* [ ] Define range length
* [ ] Define range state
* [ ] Define range progress
* [ ] Define range retry state

Example:

```text
File
┌─────────────────────────────────────────────┐
│ Chunk 1 │ Chunk 2 │ Chunk 3 │ Chunk 4 │ ... │
└─────────────────────────────────────────────┘
     │          │          │          │
     ▼          ▼          ▼          ▼
   HTTP       HTTP       HTTP       HTTP
```

## Parallel Execution

* [ ] Implement concurrent range downloads
* [ ] Limit maximum connections
* [ ] Avoid creating excessive tasks
* [ ] Track active connections
* [ ] Track per-range throughput
* [ ] Handle failed workers
* [ ] Requeue failed ranges
* [ ] Preserve completed ranges

---

# 10. Disk Writer

Disk I/O must be treated as a first-class subsystem.

* [ ] Design concurrent range writing strategy
* [ ] Support writing ranges at correct offsets
* [ ] Avoid corrupting adjacent ranges
* [ ] Minimize unnecessary file locking
* [ ] Use bounded memory buffers
* [ ] Handle sparse file strategy if appropriate
* [ ] Handle random-access writes
* [ ] Benchmark sequential vs random writes
* [ ] Test large files
* [ ] Test slow disks

---

# 11. Adaptive Scheduler

This is the core differentiating feature.

The scheduler must optimize **useful throughput**, not connection count.

## Metrics

* [ ] Measure per-connection throughput
* [ ] Measure aggregate throughput
* [ ] Measure latency
* [ ] Measure failure rate
* [ ] Measure retry frequency
* [ ] Measure throughput stability
* [ ] Track recent performance window

## Scheduler

* [ ] Define scheduler state
* [ ] Define minimum connections
* [ ] Define maximum connections
* [ ] Define concurrency adjustment interval
* [ ] Increase concurrency when useful
* [ ] Maintain concurrency when optimal
* [ ] Reduce concurrency when harmful
* [ ] Detect diminishing returns
* [ ] Prevent connection oscillation
* [ ] Add cooldown/hysteresis

Concept:

```text
                    Measure
                       │
                       ▼
                  Throughput
                       │
                       ▼
                  Scheduler
                 /    |    \
                /     |     \
               ▼      ▼      ▼
          Increase  Maintain  Reduce
```

## Scheduler Safety

* [ ] Never exceed configured maximum
* [ ] Avoid aggressive scaling
* [ ] Avoid retry storms
* [ ] Avoid server overload
* [ ] Avoid excessive connection creation
* [ ] Make scheduler deterministic in tests

---

# 12. Integrity Verification

A fast downloader that produces corrupted files is unacceptable.

* [ ] Define integrity abstraction
* [ ] Support checksum verification
* [ ] Support SHA-256
* [ ] Support SHA-512
* [ ] Support MD5 only where explicitly useful for compatibility
* [ ] Verify downloaded file
* [ ] Detect corruption
* [ ] Report integrity failure
* [ ] Define behavior after integrity failure
* [ ] Support future checksum metadata sources

---

# 13. Download Manager

Once the engine is stable, build job management.

## Queue

* [ ] Add download queue
* [ ] Queue jobs
* [ ] Remove queued jobs
* [ ] Reorder jobs
* [ ] Start jobs
* [ ] Pause jobs
* [ ] Resume jobs
* [ ] Cancel jobs
* [ ] Retry jobs

## Concurrency

* [ ] Global concurrent download limit
* [ ] Per-host connection limit
* [ ] Per-download connection limit
* [ ] Configurable limits
* [ ] Fair scheduling between downloads

## History

* [ ] Persist completed downloads
* [ ] Persist failed downloads
* [ ] Persist cancelled downloads
* [ ] Store completion time
* [ ] Store final size
* [ ] Store duration
* [ ] Store average speed

---

# 14. Bandwidth Management

* [ ] Implement global bandwidth limit
* [ ] Implement per-download bandwidth limit
* [ ] Support unlimited mode
* [ ] Implement rate calculation
* [ ] Ensure throttling does not break adaptive scheduler
* [ ] Test bandwidth limits under concurrency

---

# 15. Public Rust Library

This is a major product milestone.

Fetchr should be installable as a Cargo dependency.

Example target:

```toml
[dependencies]
fetchr = "0.x"
```

## Public API

* [ ] Decide which types are public
* [ ] Hide internal implementation details
* [ ] Stabilize public error types
* [ ] Stabilize configuration API
* [ ] Stabilize download lifecycle API
* [ ] Add Rust documentation
* [ ] Add examples
* [ ] Add integration tests
* [ ] Add API documentation tests
* [ ] Add `cargo doc` CI

## crates.io

* [ ] Decide package naming
* [ ] Verify crate name availability
* [ ] Define crate metadata
* [ ] Add repository metadata
* [ ] Add documentation metadata
* [ ] Add keywords
* [ ] Add categories
* [ ] Add README
* [ ] Add license metadata
* [ ] Publish first alpha release
* [ ] Test installation from crates.io
* [ ] Document versioning policy

---

# 16. CLI

The CLI must consume the same public Core.

```text
fetchr <URL>
```

## Commands

* [x] Download file
* [x] Specify output
* [x] Specify output directory
* [x] Configure connections
* [x] Resume
* [x] Pause
* [x] Cancel
* [x] Retry
* [x] Limit bandwidth
* [x] Show progress
* [x] Show active downloads
* [x] Show history
* [x] Remove history

## CLI UX

* [x] Human-readable progress
* [x] Machine-readable output mode
* [x] Exit codes
* [x] Structured errors
* [x] Quiet mode
* [x] Verbose mode
* [x] JSON output

---

# 17. Fetchr Daemon / Service

The daemon should sit between applications and the Core.

```text
Tauri
  │
  ▼
Fetchr API
  │
  ▼
Fetchr Daemon
  │
  ▼
Fetchr Core
```

## Daemon

* [x] Create daemon crate
* [x] Start/stop lifecycle
* [x] Background download execution
* [x] Persistent jobs
* [x] Crash recovery
* [x] Graceful shutdown
* [x] Multiple clients
* [x] IPC/API abstraction

## Local API

* [x] Define API protocol
* [x] Define request schema
* [x] Define response schema
* [x] Define event schema
* [x] Define download commands
* [x] Define progress events
* [x] Define error events
* [x] Define health endpoint
* [x] Define version endpoint

---

# 18. Desktop Application

The desktop application is a consumer of the Rust Core/API.

## Desktop Foundation

* [x] Initialize Desktop application (`fetchr-desktop`)
* [x] Configure Windows
* [x] Configure macOS
* [x] Configure Linux
* [x] Configure application metadata
* [x] Configure application icons
* [x] Configure installers
* [x] Configure auto-update strategy

## Frontend

* [x] Design desktop application architecture
* [x] Download dashboard
* [x] Active downloads
* [x] Queue
* [x] Completed downloads
* [x] Failed downloads
* [x] Download details
* [x] Settings
* [x] Bandwidth settings
* [x] Connection settings

## Download Detail

Display:

* [x] Filename
* [x] URL
* [x] Progress
* [x] Downloaded bytes
* [x] Total bytes
* [x] Current speed
* [x] Average speed
* [x] ETA
* [x] Active connections
* [x] Completed ranges
* [x] Retry state
* [x] Integrity state

## Visualization

* [x] Real-time speed graph
* [x] Download progress visualization
* [x] Connection visualization
* [x] Per-range progress visualization
* [x] Historical statistics

## Desktop Integration

* [x] System tray
* [x] Native notifications
* [x] Open downloaded file
* [x] Open containing folder
* [x] Drag & drop URL/file
* [x] Clipboard URL detection
* [x] Application startup option

---

# 19. Desktop ↔ Rust Boundary

Do not put download logic inside Tauri commands.

Recommended:

```text
Frontend
   │
   ▼
Tauri Commands / API
   │
   ▼
Fetchr Application API
   │
   ▼
Fetchr Core
```

* [x] Define thin command layer
* [x] Validate frontend requests
* [x] Convert frontend DTOs to Core types
* [x] Convert Core events to frontend events
* [x] Keep Core independent from UI
* [x] Avoid exposing internal Core types directly
* [x] Define stable desktop API

---

# 20. Desktop Persistence

* [x] Define application data directory
* [x] Define download database/state location
* [x] Store download metadata
* [x] Store settings
* [x] Store history
* [x] Store UI preferences
* [x] Handle database migration/versioning
* [x] Handle corrupted metadata
* [x] Test application restart recovery

---

# 21. Browser Integration

Implement only after Core + Daemon + Desktop are stable.

## Shared Extension

* [x] Define browser extension protocol
* [x] Capture download URL
* [x] Capture filename
* [x] Capture relevant headers when permitted
* [x] Send download request to Fetchr daemon
* [x] Display Fetchr status
* [x] Handle daemon unavailable state

## Chrome

* [x] Chrome extension (`fetchr-extension`)
* [x] Native messaging integration
* [x] Automatic download interception
* [x] Manual "Download with Fetchr"

## Firefox

* [x] Firefox extension
* [x] Native messaging integration
* [x] Automatic download interception

## Edge

* [ ] Edge extension
* [ ] Native messaging integration

---

# 22. Testing

## Unit Tests

* [ ] URL parsing
* [ ] Filename extraction
* [ ] Range calculation
* [ ] Range merging
* [ ] Retry policy
* [ ] Scheduler decisions
* [ ] State transitions
* [ ] Progress calculation
* [ ] ETA calculation
* [ ] Bandwidth limiter
* [ ] Integrity verification

## Integration Tests

* [ ] Sequential download
* [ ] Range download
* [ ] Resume
* [ ] Retry
* [ ] Redirect
* [ ] Server without Range support
* [ ] Server with Range support
* [ ] Large file
* [ ] Corrupted range
* [ ] Interrupted download
* [ ] Application restart
* [ ] Multiple simultaneous downloads

## Failure Tests

Simulate:

* [ ] Connection reset
* [ ] Timeout
* [ ] Server unavailable
* [ ] Partial response
* [ ] Invalid response
* [ ] Disk full
* [ ] Permission denied
* [ ] Application crash
* [ ] Machine restart

---

# 23. Test HTTP Server

Create a deterministic local test server.

* [ ] Normal download endpoint
* [ ] Range endpoint
* [ ] Slow endpoint
* [ ] Failing endpoint
* [ ] Random failure endpoint
* [ ] Redirect endpoint
* [ ] Invalid range endpoint
* [ ] Large file endpoint
* [ ] Checksum endpoint

The downloader must be testable without relying on public Internet servers.

---

# 24. Benchmarking

Performance claims must be reproducible.

## Benchmark Scenarios

* [ ] 1 connection
* [ ] 2 connections
* [ ] 4 connections
* [ ] 8 connections
* [ ] 16 connections
* [ ] 32 connections
* [ ] Adaptive mode

## Metrics

* [ ] Throughput
* [ ] CPU usage
* [ ] Memory usage
* [ ] Disk throughput
* [ ] Connection count
* [ ] Retry count
* [ ] Completion time

## Network Conditions

Benchmark under:

* [ ] High bandwidth / low latency
* [ ] High bandwidth / high latency
* [ ] Low bandwidth
* [ ] Unstable network
* [ ] Packet loss
* [ ] Slow server
* [ ] Connection-limited server

## Benchmark Documentation

Every published benchmark must include:

```text
Machine
CPU
RAM
OS
Network
Server
File
File Size
Connection Count
Fetchr Version
Configuration
Methodology
Results
```

---

# 25. Performance Profiling

* [ ] Profile CPU usage
* [ ] Profile memory allocations
* [ ] Profile network utilization
* [ ] Profile disk writes
* [ ] Profile scheduler
* [ ] Identify lock contention
* [ ] Identify unnecessary allocations
* [ ] Identify unnecessary copies
* [ ] Optimize only after measurement

Rule:

```text
Measure
   ↓
Identify bottleneck
   ↓
Optimize
   ↓
Benchmark again
   ↓
Document result
```

---

# 26. Security

* [ ] Validate URLs
* [ ] Prevent path traversal
* [ ] Sanitize filenames
* [ ] Validate redirects
* [ ] Define redirect limits
* [ ] Handle malicious Content-Disposition
* [ ] Prevent writing outside intended directory
* [ ] Validate downloaded ranges
* [ ] Validate checksums
* [ ] Avoid unsafe deserialization
* [ ] Audit dependencies
* [ ] Run `cargo audit`
* [ ] Run dependency checks in CI

---

# 27. Cross-Platform

## Windows

* [ ] Build
* [ ] Test
* [ ] Installer
* [ ] File permissions
* [ ] Long paths
* [ ] Notifications
* [ ] System tray

## macOS

* [ ] Build
* [ ] Test
* [ ] App bundle
* [ ] Permissions
* [ ] Notifications
* [ ] Code signing
* [ ] Notarization

## Linux

* [ ] Build
* [ ] Test
* [ ] AppImage
* [ ] `.deb`
* [ ] `.rpm` if justified
* [ ] Desktop integration

---

# 28. Release Engineering

## Rust Core

* [ ] Semantic versioning policy
* [ ] Changelog
* [ ] Release tags
* [ ] crates.io publishing
* [ ] docs.rs publishing
* [ ] GitHub release automation

## CLI

* [ ] Windows binaries
* [ ] macOS binaries
* [ ] Linux binaries
* [ ] Architecture matrix
* [ ] Release checksums

## Desktop

* [ ] Windows installer
* [ ] macOS package
* [ ] Linux package
* [ ] Auto-update
* [ ] Release channels

Suggested channels:

```text
Nightly
   ↓
Alpha
   ↓
Beta
   ↓
Stable
```

---

# 29. Documentation

## Architecture

* [ ] Architecture overview
* [ ] Core architecture
* [ ] Scheduler design
* [ ] Persistence design
* [ ] Resume algorithm
* [ ] Range download algorithm
* [ ] Retry strategy
* [ ] Integrity model

## Developer Documentation

* [ ] Core API guide
* [ ] Library usage
* [ ] CLI usage
* [ ] Daemon API
* [ ] Tauri integration
* [ ] Browser integration
* [ ] Plugin/integration guide

## Examples

* [ ] Basic Rust downloader
* [ ] Custom downloader configuration
* [ ] Progress event handling
* [ ] Cancellation
* [ ] Resume
* [ ] Multiple downloads
* [ ] Embedding Fetchr into another Rust application

---

# 30. crates.io Developer Experience

Target:

```rust
use fetchr::Downloader;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let downloader = Downloader::new();

    downloader
        .download("https://example.com/file.iso")
        .output("file.iso")
        .execute()
        .await?;

    Ok(())
}
```

* [ ] Keep simple API possible
* [ ] Provide advanced API separately
* [ ] Document defaults
* [ ] Provide configuration examples
* [ ] Provide async examples
* [ ] Provide cancellation example
* [ ] Provide progress example
* [ ] Provide resume example
* [ ] Provide advanced scheduler example

---

# 31. API Stability

Before `1.0`:

* [ ] Identify unstable APIs
* [ ] Mark experimental features
* [ ] Avoid unnecessary public types
* [ ] Review naming consistency
* [ ] Review error model
* [ ] Review configuration model
* [ ] Review async API
* [ ] Review cancellation semantics
* [ ] Review event semantics
* [ ] Review backward compatibility

Do not rush to `1.0`.

Suggested:

```text
0.1.x  Core prototype
0.2.x  Parallel engine
0.3.x  Resume + persistence
0.4.x  Download manager
0.5.x  Daemon/API
0.6.x  Desktop integration
0.7.x  Browser integration
0.8.x  Stabilization
0.9.x  Release candidate
1.0.0  Stable public API
```

---

# 32. MVP Definition

The first real Fetchr MVP should NOT include everything.

## MVP Core

* [ ] HTTP/HTTPS
* [ ] Sequential download
* [ ] Streaming writes
* [ ] Progress
* [ ] Redirects
* [ ] Retry
* [ ] Resume
* [ ] HTTP Range
* [ ] Parallel ranges
* [ ] Basic scheduler
* [ ] Integrity verification
* [ ] Persistent state

## MVP CLI

* [ ] Download
* [ ] Output path
* [ ] Resume
* [ ] Progress
* [ ] Connection configuration
* [ ] Retry

## MVP Desktop

* [ ] Add download
* [ ] Active download list
* [ ] Progress
* [ ] Speed
* [ ] ETA
* [ ] Pause
* [ ] Resume
* [ ] Cancel
* [ ] Retry
* [ ] Download history
* [ ] Settings

---

# 33. Explicitly Do NOT Build Yet

Avoid scope explosion.

* [ ] Do NOT build browser extensions before the Core is stable
* [ ] Do NOT build media downloading
* [ ] Do NOT bypass protected streaming platforms
* [ ] Do NOT build torrent support
* [ ] Do NOT build cloud storage synchronization
* [ ] Do NOT build an account system
* [ ] Do NOT build a backend SaaS service
* [ ] Do NOT make Tauri part of the Core
* [ ] Do NOT duplicate download logic in the frontend
* [ ] Do NOT optimize without benchmarks
* [ ] Do NOT publish unstable internal APIs as public APIs

---

# 34. Milestones

## Milestone 01 — Workspace

* [ ] Cargo workspace
* [ ] Core crate
* [ ] HTTP crate
* [ ] Storage crate
* [ ] CLI crate
* [ ] Test infrastructure
* [ ] CI

**Definition of Done:** project compiles and workspace architecture is established.

---

## Milestone 02 — Sequential Engine

* [ ] HTTP/HTTPS
* [ ] Streaming
* [ ] File naming
* [ ] Progress
* [ ] Redirects
* [ ] Retry

**Definition of Done:** Fetchr can reliably download files from HTTP/HTTPS.

---

## Milestone 03 — Resume

* [ ] Persistent metadata
* [ ] Download state
* [ ] Resume
* [ ] Recovery
* [ ] Interrupted transfer tests

**Definition of Done:** killing Fetchr during a large download does not require starting from zero.

---

## Milestone 04 — Parallel Engine

* [ ] Range support
* [ ] Chunk model
* [ ] Concurrent connections
* [ ] Range retries
* [ ] Disk writer

**Definition of Done:** Fetchr can safely download supported files through parallel byte ranges.

---

## Milestone 05 — Adaptive Scheduler

* [ ] Metrics
* [ ] Scheduler
* [ ] Dynamic concurrency
* [ ] Stability controls
* [ ] Benchmarks

**Definition of Done:** adaptive mode demonstrably improves or maintains throughput without unnecessary connection overhead.

---

## Milestone 06 — Developer Library

* [ ] Public API
* [ ] Documentation
* [ ] Examples
* [ ] Integration tests
* [ ] crates.io alpha

**Definition of Done:**

```toml
fetchr = "0.x"
```

can be added to another Rust project and used as a library.

---

## Milestone 07 — Download Manager

* [ ] Queue
* [ ] Pause
* [ ] Resume
* [ ] Cancel
* [ ] Retry
* [ ] History
* [ ] Bandwidth limits

**Definition of Done:** Fetchr behaves as a complete download manager through the CLI/API.

---

## Milestone 08 — Daemon

* [ ] Background service
* [ ] Persistent jobs
* [ ] IPC/API
* [ ] Multiple clients
* [ ] Crash recovery

**Definition of Done:** applications can control Fetchr without embedding the download engine themselves.

---

## Milestone 09 — Tauri Desktop

* [ ] Tauri shell
* [ ] Dashboard
* [ ] Queue UI
* [ ] Download detail
* [ ] Settings
* [ ] Notifications
* [ ] System tray
* [ ] Windows
* [ ] macOS
* [ ] Linux

**Definition of Done:** a normal user can install Fetchr and manage downloads without touching the terminal.

---

## Milestone 10 — Browser Integration

* [ ] Daemon integration
* [ ] Chrome
* [ ] Firefox
* [ ] Edge
* [ ] Native messaging
* [ ] Automatic interception

**Definition of Done:** users can send browser downloads directly to Fetchr.

---

# 35. Final Product Architecture

The long-term architecture should converge toward:

```text
                       ┌───────────────────┐
                       │    Fetchr Core    │
                       │                   │
                       │ Download Engine   │
                       │ Scheduler         │
                       │ Retry             │
                       │ Persistence       │
                       │ Integrity         │
                       │ Disk I/O           │
                       └─────────┬─────────┘
                                 │
                ┌────────────────┼────────────────┐
                │                │                │
                ▼                ▼                ▼
             Library           Daemon            CLI
                │                │
                │                │
                │         ┌──────┴──────┐
                │         │             │
                │         ▼             ▼
                │      Desktop       Browser
                │       Tauri       Extensions
                │
                ▼
             crates.io
```

The strategic goal is:

> **Build Fetchr once at the Rust Core level, then expose it everywhere.**

The desktop application is an interface.

The CLI is an interface.

The daemon is an interface.

The browser extension is an interface.

**The Rust download engine is the product.**

---

# 36. CTO Priority Order

When deciding what to implement next, follow this order:

```text
1. Correctness
      ↓
2. Reliability
      ↓
3. Resume / Recovery
      ↓
4. Parallel Downloads
      ↓
5. Adaptive Scheduling
      ↓
6. Benchmarking
      ↓
7. Public Rust API
      ↓
8. CLI
      ↓
9. Daemon
      ↓
10. Tauri Desktop
      ↓
11. Browser Integration
      ↓
12. Ecosystem / SDK
```

Never reverse this order just to make the application look impressive.

A beautiful desktop application sitting on top of an unreliable downloader is not Fetchr.

A rock-solid Rust download engine that can later power CLI, Tauri, browser integrations, and third-party applications **is Fetchr**.
