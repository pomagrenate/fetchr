# Quick Start Guide

Get started with the fetchr benchmark framework in 5 minutes.

## Prerequisites

### Windows Native
- Windows 10/11 or Windows Server 2019+
- PowerShell 5.1+
- Rust toolchain (cargo)
- Optional: Clumsy for network simulation

### Linux Bare-Metal
- Linux kernel 5.0+ (for io_uring support)
- Bash 4.0+
- Rust toolchain (cargo)
- Optional: tc (traffic control) for network simulation

## Installation

1. **Clone the repository** (if not already done):
```bash
git clone https://github.com/pomagrenate/fetchr.git
cd fetchr
```

2. **Set up the benchmark environment**:

**Windows:**
```powershell
cd benchmarks/scripts/windows
.\Setup-Environment.ps1
```

**Linux:**
```bash
cd benchmarks/scripts/linux
chmod +x *.sh
./setup-environment.sh
```

## Run Your First Benchmark

### Quick Test (Baseline Performance)

**Windows:**
```powershell
.\Run-Benchmarks.ps1 -Workload baseline -Engine fetchr -Iterations 1
```

**Linux:**
```bash
./run-benchmarks.sh --workload baseline --engine fetchr --iterations 1
```

### Full Comparison (All Engines)

**Windows:**
```powershell
.\Run-Benchmarks.ps1 -Workload baseline -Engine all -Iterations 3
```

**Linux:**
```bash
./run-benchmarks.sh --workload baseline --engine all --iterations 3
```

## Generate Reports

After running benchmarks, generate a performance report:

**Windows:**
```powershell
.\Collect-Metrics.ps1
```

**Linux:**
```bash
./collect-metrics.sh
```

This will create a detailed Markdown report in the `benchmarks/reports/` directory.

## Advanced Usage

### Run Specific Workloads

```powershell
# Windows
.\Run-Benchmarks.ps1 -Workload lfn      # High-bandwidth, high-latency
.\Run-Benchmarks.ps1 -Workload disk     # Disk pre-allocation
.\Run-Benchmarks.ps1 -Workload tail     # Slow connection stalling
.\Run-Benchmarks.ps1 -Workload small    # Small-file ingestion
```

```bash
# Linux
./run-benchmarks.sh --workload lfn
./run-benchmarks.sh --workload disk
./run-benchmarks.sh --workload tail
./run-benchmarks.sh --workload small
```

### Network Simulation

**Windows (Clumsy):**
1. Download and install Clumsy from http://jagt.github.io/clumsy/
2. Configure filter: `outbound and ip.DstAddr == 127.0.0.1`
3. Set Lag: 50ms, Drop: 0.2%
4. Start Clumsy before running benchmarks

**Linux (tc/netem):**
```bash
# Apply network conditions
sudo ./tc-config.sh apply 50 0.2

# Run benchmarks
./run-benchmarks.sh --workload lfn

# Remove network conditions
sudo ./tc-config.sh remove
```

### Custom Concurrency Levels

Edit the workload configuration files in `benchmarks/workloads/` to customize test parameters.

## Understanding Results

### Key Metrics

- **Throughput (MB/s)**: Data transfer rate
- **CPU Usage (%)**: Processor utilization during download
- **Memory (MB)**: Peak working set memory
- **Fragments**: Physical file fragments (lower is better)
- **CPU Cost/GB**: CPU time required per GB transferred

### Interpreting Scores

- **Higher throughput** = Better performance
- **Lower CPU usage** = More efficient
- **Lower memory** = Less resource intensive
- **Fewer fragments** = Better disk I/O pattern
- **Lower CPU/GB** = More efficient resource utilization

## Troubleshooting

### "Configuration not found" error
Run the setup script first:
```powershell
.\Setup-Environment.ps1  # Windows
./setup-environment.sh  # Linux
```

### "Engine not available" warning
Install the missing engine:
```bash
# aria2
sudo apt-get install aria2  # Linux
choco install aria2  # Windows

# axel
sudo apt-get install axel  # Linux
choco install axel  # Windows
```

### "Mock server failed to start"
Check if port 8080 is available:
```bash
netstat -an | grep 8080  # Linux
netstat -an | findstr 8080  # Windows
```

## Next Steps

- Read the comprehensive [BENCHMARKING_GUIDE.md](BENCHMARKING_GUIDE.md) for detailed methodology
- Explore workload configurations in `benchmarks/workloads/`
- Customize the report template in `benchmarks/reports/template.md`
- Contribute your own workloads and metrics

## Support

For issues or questions:
1. Check the [BENCHMARKING_GUIDE.md](BENCHMARKING_GUIDE.md) troubleshooting section
2. Review the main [README.md](../README.md) for project information
3. Open an issue on GitHub for bugs or feature requests
