# Contributing to Fetchr ⚡

Thank you for your interest in contributing to **Fetchr**! We welcome contributions from developers of all skill levels. Whether you are fixing a bug, adding new download features, enhancing the desktop UI dashboard, or improving documentation, your help is greatly appreciated.

---

## 📜 Table of Contents

1. [Code of Conduct](#code-of-conduct)
2. [Getting Started](#getting-started)
3. [Development Environment Setup](#development-environment-setup)
4. [Project Architecture Overview](#project-architecture-overview)
5. [Development & Testing Workflow](#development--testing-workflow)
6. [Submitting Pull Requests](#submitting-pull-requests)
7. [Reporting Issues & Bugs](#reporting-issues--bugs)

---

## 🤝 Code of Conduct

Please help us maintain a welcoming and inclusive community. Be respectful, constructive, and polite in all issues, pull requests, and discussions.

---

## 🚀 Getting Started

Before contributing:
- Search existing [GitHub Issues](https://github.com/pomagrenate/fetchr/issues) to ensure your feature or bug fix is not already being addressed.
- Fork the repository to your GitHub account.

---

## 🛠️ Development Environment Setup

### Prerequisites
- **Rust Toolchain**: 1.75.0 or newer (`rustup update stable`)
- **Git**: Installed and configured

### Clone Repository
```bash
git clone https://github.com/YOUR_USERNAME/fetchr.git
cd fetchr
```

---

## 🏗️ Project Architecture Overview

Fetchr is structured as a modular Cargo workspace:

- `crates/fetchr-core` — Core download orchestrator, rate limiter, and queue manager.
- `crates/fetchr-http` — Async HTTP transport layer, byte-range probes, and header parsers.
- `crates/fetchr-scheduler` — Byte-range chunk partitioner and AIMD adaptive concurrency scaling.
- `crates/fetchr-storage` — Embedded SQLite task database (`~/.fetchr/fetchr.db`) and metadata persistence.
- `crates/fetchr-integrity` — Streaming checksum verification (SHA256, SHA512, MD5).
- `crates/fetchr-daemon` — Background daemon service & IPC JSON-RPC listener (`127.0.0.1:9140`).
- `crates/fetchr-desktop` — Desktop UI backend server (`127.0.0.1:9141`) & modern dashboard (`ui/`).
- `crates/fetchr-extension` — Browser Native Messaging host protocol reader/writer.
- `crates/fetchr-cli` — Command line interface tool.

---

## 🧪 Development & Testing Workflow

Before submitting changes, ensure your code builds cleanly and passes all workspace tests and linter rules.

### 1. Check Workspace Compilation
```bash
cargo check --workspace
```

### 2. Run All Unit & Integration Tests
```bash
cargo test --workspace
```

### 3. Run Clippy Linter
```bash
cargo clippy --workspace -- -D warnings
```

### 4. Check Formatting
```bash
cargo fmt --check
```

---

## 📤 Submitting Pull Requests

1. **Create a Feature Branch**:
   ```bash
   git checkout -b feat/my-new-feature
   ```

2. **Commit Your Changes**:
   Use clear, concise commit messages following standard conventions (`feat:`, `fix:`, `docs:`, `test:`):
   ```bash
   git commit -m "feat: Add dynamic connection throttling option"
   ```

3. **Push to Your Fork & Open PR**:
   ```bash
   git push origin feat/my-new-feature
   ```
   Open a Pull Request on GitHub against the `main` branch of `pomagrenate/fetchr`. Describe your changes in detail and reference relevant issue numbers.

---

## 🐛 Reporting Issues & Bugs

If you discover a bug, please open a [Bug Report](https://github.com/pomagrenate/fetchr/issues/new?template=bug_report.md) including:
- Operating system & architecture
- Fetchr version (`fetchr --version`)
- Exact command run or UI steps taken
- Error messages or panic backtraces

---

Thank you for helping build **Fetchr** into the fastest, most reliable Rust download engine! ⚡
