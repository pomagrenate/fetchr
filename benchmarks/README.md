# Fetchr Benchmark Framework

Publication-grade benchmark framework for systematic performance evaluation of fetchr against industry-standard download engines.

## 🚀 Quick Start

Get started in 5 minutes with the [Quick Start Guide](QUICK_START.md).

```powershell
# Windows
cd benchmarks/scripts/windows
.\Setup-Environment.ps1
.\Run-Benchmarks.ps1 -Workload baseline
```

```bash
# Linux
cd benchmarks/scripts/linux
./setup-environment.sh
./run-benchmarks.sh --workload baseline
```

## 📚 Documentation

- **[Quick Start Guide](QUICK_START.md)** - Get started in 5 minutes
- **[Comprehensive Benchmarking Guide](BENCHMARKING_GUIDE.md)** - Detailed methodology and best practices
- **[Workload Configurations](workloads/)** - Test scenario definitions
- **[Report Template](reports/template.md)** - Standardized reporting format

## Architecture Overview

This framework provides deterministic, reproducible benchmarking across Windows Native (IOCP) and Linux Bare-Metal (epoll/io_uring) environments, explicitly avoiding WSL virtualization artifacts.

### Target Engines

- **fetchr**: Adaptive multi-connection Rust engine (baseline)
- **aria2**: Multi-connection, multi-source C++ standard
- **curl**: Battle-tested single-connection baseline
- **Axel**: Classic multi-threaded chunked downloader
- **MWget**: Alternative multi-threaded downloader

## Directory Structure

```
benchmarks/
├── README.md                    # This file
├── QUICK_START.md               # Quick start guide
├── BENCHMARKING_GUIDE.md        # Comprehensive methodology
├── mock-server/                 # Local controlled test server
│   ├── Cargo.toml
│   └── src/
│       └── main.rs
├── scripts/
│   ├── windows/                 # Windows Native automation
│   │   ├── Run-Benchmarks.ps1
│   │   ├── Collect-Metrics.ps1
│   │   └── Setup-Environment.ps1
│   └── linux/                   # Linux Bare-Metal automation
│       ├── run-benchmarks.sh
│       ├── collect-metrics.sh
│       └── setup-environment.sh
├── workloads/                   # Test workload configurations
│   ├── lfn-saturation.yaml
│   ├── disk-preallocation.yaml
│   ├── tail-chunk.yaml
│   ├── small-file-ingestion.yaml
│   └── baseline.yaml
├── results/                     # Benchmark results storage
│   └── .gitkeep
└── reports/                     # Generated comparison reports
    └── template.md
```

## Workload Categories

### 1. High-Bandwidth, High-Latency Saturation (LFN)

Simulates Long Fat Networks with:
- 1 Gbps / 10 Gbps pipe simulation
- RTT: 50ms – 150ms
- Packet loss: 0.1% – 0.5%
- Concurrency scaling: 4, 8, 16, 32 chunks

Tests TCP window saturation and concurrency scaling limits.

### 2. Extreme Disk Pre-allocation & Non-Sequential Assembly

Tests storage I/O characteristics:
- File sizes: 5 GB, 20 GB, 50 GB
- Pre-allocation mechanisms comparison
- Physical disk fragmentation measurement
- Disk write amplification analysis
- Storage I/O wait latency tracking

### 3. Slow Connection Stalling & Dynamic Resegmentation

Tests adaptive scheduling behavior:
- Intentional throttling to 10 KB/s for single chunk
- Dynamic re-chunking behavior verification
- Tail-chunk problem handling
- Worker thread utilization under degraded conditions

### 4. Batch Small-File High-Concurrency Ingestion

Tests HTTP protocol efficiency:
- 5,000 – 10,000 concurrent small files
- File sizes: 10 KB – 500 KB
- HTTP/1.1 Keep-Alive connection pooling
- HTTP/2 multiplexing (if available)
- Task runtime scheduling overhead

### 5. Baseline Performance

Reference performance without network degradation:
- Ideal conditions for engine comparison
- Statistical baseline for workload impact analysis
- Inherent engine characteristic identification

## Metrics Collection

### Windows Native Metrics

- **CPU**: `Processor(_Total)\% Processor Time`
- **Memory**: `Process(fetchr)\Working Set`
- **Disk**: Disk queue depth, write amplification
- **Network**: Goodput vs throughput ratio
- **File System**: Fragmentation count (via `contig.exe`)

### Linux Bare-Metal Metrics

- **CPU**: IPC, L1-D/LLC cache misses, context switches
- **Memory**: Minor page faults, RSS
- **Disk**: I/O wait latency, fragmentation (via `filefrag`)
- **Network**: Wire protocol overhead, TCP retransmissions

## Result Reporting

Results are generated as standardized Markdown comparison matrices:

```markdown
| Engine   | Throughput (MB/s) | Peak RSS (MB) | CPU/GB | Fragments | Status |
|----------|-------------------|---------------|---------|-----------|--------|
| fetchr   | 892.3             | 128           | 0.12    | 1         | PASS   |
| aria2    | 845.7             | 156           | 0.18    | 3         | PASS   |
| curl     | 823.1             | 45            | 0.08    | 1         | PASS   |
| Axel     | 812.4             | 89            | 0.15    | 2         | PASS   |
```

## Requirements

### Windows Native
- PowerShell 5.1+
- Windows 10/11 or Windows Server 2019+
- Clumsy or WinDivert for traffic control
- Sysinternals Suite (contig.exe, procmon.exe)

### Linux Bare-Metal
- Bash 4.0+
- Linux kernel 5.0+ (for io_uring support)
- `tc` (traffic control) with netem
- `perf` for hardware counters
- `e2fsprogs` for filefrag

## Controlled Testbed

The framework uses a local mock server over loopback to eliminate external network variability. Traffic control tools inject deterministic latency and packet loss:

**Windows**: Clumsy with filter rules
**Linux**: `tc qdisc add dev lo root netem delay 50ms loss 0.2%`

## Extending the Framework

To add new workloads, create YAML configuration files in `workloads/` following the existing schema. To add new engines, extend the engine configuration in the respective platform script.

## License

MIT License - See parent repository for details.
