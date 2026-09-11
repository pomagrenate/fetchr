# Fetchr Benchmarking Guide

Publication-grade benchmark methodology for systematic performance evaluation of fetchr against industry-standard download engines.

## Table of Contents

1. [Overview](#overview)
2. [Architecture](#architecture)
3. [Targeted Head-to-Head Adversarial Workloads](#targeted-head-to-head-adversarial-workloads)
4. [Local Controlled Reproducible Testbed](#local-controlled-reproducible-testbed)
5. [Metrics Hardware Counters & Observability](#metrics-hardware-counters--observability)
6. [Automated Execution Scripts](#automated-execution-scripts)
7. [Results Analysis & Reporting](#results-analysis--reporting)
8. [Platform-Specific Considerations](#platform-specific-considerations)
9. [Best Practices](#best-practices)
10. [Troubleshooting](#troubleshooting)

## Overview

This benchmark framework provides deterministic, reproducible performance evaluation across Windows Native (IOCP) and Linux Bare-Metal (epoll/io_uring) environments, explicitly avoiding WSL virtualization artifacts that distort filesystem I/O measurements.

### Design Principles

1. **Deterministic Testing**: Local mock server over loopback eliminates external network variability
2. **Architectural Fidelity**: Tests actual I/O models (IOCP vs epoll/io_uring) rather than virtualized approximations
3. **Adversarial Workloads**: Test scenarios designed to expose specific architectural bottlenecks
4. **Comprehensive Metrics**: Collect hardware-level performance counters and file system characteristics
5. **Publication-Grade Results**: Statistical rigor and reproducible methodology suitable for technical publications

### Target Engines

- **fetchr**: Adaptive multi-connection Rust engine (baseline)
- **aria2**: Multi-connection, multi-source C++ standard
- **curl**: Battle-tested single-connection baseline
- **Axel**: Classic multi-threaded chunked downloader
- **MWget**: Alternative multi-threaded downloader (optional)

## Architecture

### Component Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    Benchmark Controller                       │
│  (PowerShell/Bash - Workload orchestration & metrics)        │
└────────────────────┬────────────────────────────────────────┘
                     │
        ┌────────────┼────────────┐
        │            │            │
┌───────▼──────┐ ┌──▼──────────┐ ┌▼──────────────┐
│   Mock Server │ │  Engine A   │ │  Engine B     │
│  (Hyper/Rust) │ │ (fetchr)    │ │  (aria2)      │
│  • Traffic    │ │ • Tokio     │ │ • libcurl     │
│    Control    │ │   IOCP/     │ │ • Multi-conn  │
│  • File       │ │   epoll     │ │               │
│    Generation │ │ • Adaptive  │ │               │
└───────────────┘ └─────────────┘ └───────────────┘
        │                 │                 │
        └─────────────────┴─────────────────┘
                          │
                   ┌──────▼──────┐
                   │  Results    │
                   │  Collector  │
                   └─────────────┘
```

### Data Flow

1. **Controller** starts mock server with workload-specific network conditions
2. **Controller** executes download engines against mock server
3. **Mock Server** serves files with artificial latency/packet loss
4. **Metrics Collector** gathers system metrics during execution
5. **Results Aggregator** processes metrics and generates reports

## Targeted Head-to-Head Adversarial Workloads

### 1. High-Bandwidth, High-Latency Saturation (Long Fat Networks - LFN)

**Objective**: Test TCP window saturation and concurrency scaling limits under realistic LFN conditions.

**Network Profile**:
- Bandwidth: 1 Gbps / 10 Gbps simulation
- RTT: 50ms – 150ms (configurable)
- Packet loss: 0.1% – 0.5% (configurable)
- Bufferbloat: Simulated via queue delay

**Test Parameters**:
```yaml
concurrency_levels: [4, 8, 16, 32]
file_sizes: [100MB, 1GB, 5GB]
iterations: 3
```

**Architectural Bottlenecks Exposed**:
- TCP window scaling efficiency
- Connection multiplexing overhead
- Adaptive concurrency response time
- Buffer management strategies

**Key Metrics**:
- **Throughput Saturation**: % of theoretical bandwidth achieved
- **TCP Window Utilization**: Actual window size vs optimal
- **Connection Efficiency**: Throughput per connection
- **Packet Loss Recovery**: Retransmission rate and impact

**Expected Behavior**:
- Ideal engines should scale throughput with concurrency up to bandwidth limit
- Poor implementations show diminishing returns or degradation at high concurrency
- Adaptive engines should optimize concurrency based on RTT/loss feedback

### 2. Extreme Disk Pre-allocation & Non-Sequential Chunk Assembly

**Objective**: Evaluate storage I/O efficiency and file system fragmentation under random write patterns.

**Test Parameters**:
```yaml
file_sizes: [5GB, 20GB, 50GB]
concurrency_levels: [8, 16]
preallocation_methods: ["set_file_valid_data", "fallocate", "sparse", "on_the_fly"]
```

**Architectural Bottlenecks Exposed**:
- Pre-allocation strategy effectiveness
- Random write performance degradation
- File system fragmentation
- Write amplification ratio

**Key Metrics**:
- **Fragmentation Count**: Physical file fragments (via `contig.exe`/`filefrag`)
- **Write Amplification**: Ratio of bytes written to file size
- **I/O Wait Latency**: Time blocked on disk I/O
- **Physical Extent Count**: Number of contiguous storage blocks

**Platform-Specific Mechanisms**:

**Windows Native**:
```powershell
# SetFileValidData for instant allocation
[DllImport("kernel32.dll")]
static extern bool SetFileValidData(IntPtr hFile, long ValidDataLength);

# Alternative: SetInformationFile with FileEndOfFileInformation
```

**Linux Bare-Metal**:
```bash
# fallocate for contiguous allocation
fallocate -l 5G testfile.bin

# Alternative: posix_fallocate for portability
```

**Expected Behavior**:
- Optimal engines use platform-specific pre-allocation to minimize fragmentation
- Poor implementations cause excessive fragmentation with large files
- Sparse allocation should show instant allocation but potential runtime fragmentation

### 3. Slow Connection Stalling & Dynamic Resegmentation (Tail-Chunk Problem)

**Objective**: Test adaptive scheduling behavior when individual chunks degrade.

**Test Parameters**:
```yaml
adaptive_throttle:
  enabled: true
  throttle_chunks: ["0"]  # Throttle first chunk
  throttle_speed_bps: 10000  # 10 KB/s
  throttle_duration_percent: 80
```

**Architectural Bottlenecks Exposed**:
- Adaptive scheduling responsiveness
- Dynamic range redistribution
- Worker thread utilization under imbalance
- Tail chunk optimization strategies

**Key Metrics**:
- **Adaptive Response Time**: Time to detect and respond to slow chunk
- **Worker Utilization**: % of time workers are active vs idle
- **Resplitting Efficiency**: Effectiveness of dynamic range redistribution
- **Tail Chunk Delay**: Additional time caused by slowest chunk

**Test Scenarios**:
1. **Gradual Degradation**: Chunk slows linearly over time
2. **Sudden Degradation**: Chunk immediately drops to throttled speed
3. **Intermittent Degradation**: Chunk alternates between fast/slow

**Expected Behavior**:
- Adaptive engines should detect slow chunks and redistribute work
- Non-adaptive engines wait for slowest chunk (classical tail latency problem)
- Optimal solutions maintain high worker utilization despite degradation

### 4. Batch Small-File High-Concurrency Ingestion

**Objective**: Evaluate HTTP protocol efficiency and connection pooling overhead.

**Test Parameters**:
```yaml
file_count: 10000
file_size_range: [10KB, 500KB]
concurrency_levels: [16, 32]
protocols: ["http1.1", "http2"]
```

**Architectural Bottlenecks Exposed**:
- HTTP/1.1 Keep-Alive connection pooling
- HTTP/2 multiplexing efficiency
- DNS resolution caching
- TCP handshake overhead
- Task scheduling overhead

**Key Metrics**:
- **Files Per Second**: Total throughput metric
- **Connection Reuse Rate**: % of requests using existing connections
- **Protocol Overhead**: Ratio of protocol bytes to payload bytes
- **Scheduling Overhead**: Per-file processing time (excluding transfer)
- **DNS Cache Hit Rate**: % of requests served from DNS cache

**Protocol-Specific Tests**:

**HTTP/1.1**:
```yaml
keep_alive: true
max_connections_per_host: [6, 12, 24]
pipelining: false
```

**HTTP/2**:
```yaml
multiplexing: true
max_concurrent_streams: [100, 200, 400]
server_push: false
```

**Expected Behavior**:
- Optimal engines maximize connection reuse and minimize protocol overhead
- HTTP/2 should show advantages with high concurrency
- Poor implementations create excessive connection overhead

## Local Controlled Reproducible Testbed

### Mock Server Architecture

The custom Rust mock server provides deterministic network conditions over loopback, eliminating external variability.

**Features**:
- Configurable Range request support
- Artificial latency injection
- Packet loss simulation
- Per-chunk throttling for tail-chunk testing
- Adaptive throttling patterns

**Usage**:
```bash
# Basic usage
cargo run --release -p fetchr-mock-server -- --bind 127.0.0.1:8080

# With network conditions
cargo run --release -p fetchr-mock-server -- \
  --bind 127.0.0.1:8080 \
  --latency-ms 50 \
  --loss-rate 0.002

# With adaptive throttling
cargo run --release -p fetchr-mock-server -- \
  --bind 127.0.0.1:8080 \
  --adaptive-throttle \
  --throttle-chunks "0" \
  --throttle-speed 10000
```

### Network Traffic Control

#### Windows Native (Clumsy)

**Installation**: Download from http://jagt.github.io/clumsy/

**Configuration**:
```
Filter: outbound and ip.DstAddr == 127.0.0.1
Lag: 50ms
Drop: 0.2%
Duplicate: 0%
Tamper: 0%
```

**Automation**:
```powershell
# Start Clumsy with configuration
Start-Process clumsy -ArgumentList "-f clumsy-config.txt"

# Configuration file format
outbound and ip.DstAddr == 127.0.0.1
lag;50
drop;0.2
```

#### Linux Bare-Metal (tc/netem)

**Installation**:
```bash
# Debian/Ubuntu
sudo apt-get install tc

# RHEL/CentOS
sudo yum install tc
```

**Configuration**:
```bash
# Apply traffic control
sudo tc qdisc del dev lo root 2>/dev/null || true
sudo tc qdisc add dev lo root netem delay 50ms loss 0.2%

# Verify configuration
sudo tc qdisc show dev lo

# Remove traffic control
sudo tc qdisc del dev lo root
```

**Advanced Configuration**:
```bash
# Complex network profile
sudo tc qdisc add dev lo root netem \
  delay 50ms 10ms 25% \
  loss 0.2% 25% \
  duplicate 1% \
  corrupt 0.1%

# Rate limiting
sudo tc qdisc add dev lo root tbf rate 1gbit burst 32kbit latency 400ms
```

### File System Preparation

#### Windows Native (NTFS)

**Preparation**:
```powershell
# Format test volume with optimal settings
Format-Volume -DriveLetter D -FileSystem NTFS -AllocationUnitSize 64KB

# Disable 8.3 name generation for performance
fsutil 8dot3name set D: 0

# Disable last access updates
fsutil behavior set disablelastaccess 1
```

#### Linux Bare-Metal (ext4/XFS)

**Preparation**:
```bash
# Format with optimal settings
sudo mkfs.ext4 -O large_file,extent,flex_block -b 4096 /dev/sdX1

# Mount with optimal options
sudo mount -o noatime,nodiratime,data=writeback /dev/sdX1 /mnt/benchmark

# Tune filesystem
sudo sysctl -w vm.dirty_ratio=15
sudo sysctl -w vm.dirty_background_ratio=5
```

## Metrics Hardware Counters & Observability

### Windows Native Metrics

#### Performance Counters

**CPU Metrics**:
```powershell
# Processor time
Get-Counter "\Processor(_Total)\% Processor Time"

# Process-specific CPU
Get-Counter "\Process(fetchr)\% Processor Time"
```

**Memory Metrics**:
```powershell
# Working set
Get-Counter "\Process(fetchr)\Working Set"

# Private bytes
Get-Counter "\Process(fetchr)\Private Bytes"
```

**Disk Metrics**:
```powershell
# Disk queue depth
Get-Counter "\PhysicalDisk(_Total)\Avg. Disk Queue Length"

# Disk latency
Get-Counter "\PhysicalDisk(_Total)\Avg. Disk sec/Transfer"

# Disk bytes/sec
Get-Counter "\PhysicalDisk(_Total)\Disk Bytes/sec"
```

**Network Metrics**:
```powershell
# Network interface throughput
Get-Counter "\Network Interface(*)\Bytes Total/sec"

# TCP segments
Get-Counter "\TCPv4\Segments Received/sec"
Get-Counter "\TCPv4\Segments Sent/sec"
```

#### Sysinternals Tools

**File Fragmentation Analysis**:
```powershell
# Analyze fragmentation
contig -v testfile.bin

# Expected output example:
# testfile.bin: 3 fragments found
```

**File System Monitoring**:
```powershell
# Monitor file operations with Procmon
procmon /accepteula /backingfile benchmark.pml /minimized
```

### Linux Bare-Metal Metrics

#### Hardware Performance Counters (perf)

**Installation**:
```bash
# Debian/Ubuntu
sudo apt-get install linux-tools-common linux-tools-generic

# RHEL/CentOS
sudo yum install perf
```

**Usage**:
```bash
# Basic hardware counters
perf stat -e cycles,instructions,cache-references,cache-misses,context-switches,page-faults \
  fetchr http://127.0.0.1:8080/files/1GB.bin -o testfile.bin

# Advanced analysis
perf stat -e \
  cycles,instructions,instructions:u,instructions:k, \
  cache-references,cache-misses,cache-references:u,cache-misses:u, \
  branch-misses,branch-instructions, \
  context-switches,cpu-migrations,page-faults,minor-faults,major-faults \
  fetchr http://127.0.0.1:8080/files/1GB.bin -o testfile.bin
```

**Key Metrics**:
- **IPC** (Instructions Per Cycle): CPU efficiency indicator
- **Cache Miss Rate**: Memory access efficiency
- **Context Switches**: Scheduling overhead
- **Page Faults**: Memory management efficiency

#### File System Metrics

**Fragmentation Analysis**:
```bash
# Analyze file fragmentation
filefrag -v testfile.bin

# Expected output example:
# testfile.bin: 3 extents found
```

**I/O Statistics**:
```bash
# Real-time I/O monitoring
iostat -x 1

# Detailed I/O analysis
iotop -o
```

#### Network Metrics

**Interface Statistics**:
```bash
# Interface throughput
sar -n DEV 1

# TCP statistics
ss -s
netstat -s
```

**TCP Analysis**:
```bash
# TCP retransmissions
ss -ti

# Connection states
ss -tan
```

### Cross-Platform Metrics

#### Goodput vs Throughput

**Calculation**:
```python
goodput = (file_size / duration)  # Application-level throughput
throughput = (interface_bytes / duration)  # Wire-level throughput
efficiency = (goodput / throughput) * 100
```

**Interpretation**:
- High efficiency (>90%): Good protocol implementation
- Medium efficiency (70-90%): Acceptable overhead
- Low efficiency (<70%): Excessive protocol overhead

#### Resource Efficiency Metrics

**CPU Cost per GB**:
```python
cpu_cost_per_gb = (avg_cpu_usage_percent) / (total_gb_transferred)
```

**Memory Efficiency**:
```python
memory_efficiency = (throughput_mbps) / (peak_memory_mb)
```

**Overall Efficiency Score**:
```python
efficiency_score = (throughput_mbps) / (cpu_usage_percent * memory_mb / 100)
```

## Automated Execution Scripts

### Windows Native

#### Setup Environment
```powershell
cd benchmarks/scripts/windows
.\Setup-Environment.ps1
```

#### Run Benchmarks
```powershell
# Run all workloads
.\Run-Benchmarks.ps1 -Workload all

# Run specific workload
.\Run-Benchmarks.ps1 -Workload lfn

# Run specific engine
.\Run-Benchmarks.ps1 -Engine fetchr

# Custom iterations
.\Run-Benchmarks.ps1 -Iterations 5

# Verbose output
.\Run-Benchmarks.ps1 -Verbose
```

#### Collect Metrics
```powershell
# Generate report from latest results
.\Collect-Metrics.ps1

# Generate from specific results file
.\Collect-Metrics.ps1 -ResultsFile results/benchmark-20240101-120000.json

# Detailed report
.\Collect-Metrics.ps1 -Detailed
```

### Linux Bare-Metal

#### Setup Environment
```bash
cd benchmarks/scripts/linux
chmod +x *.sh
./setup-environment.sh
```

#### Run Benchmarks
```bash
# Run all workloads
./run-benchmarks.sh --workload all

# Run specific workload
./run-benchmarks.sh --workload lfn

# Run specific engine
./run-benchmarks.sh --engine fetchr

# Custom iterations
./run-benchmarks.sh --iterations 5

# Verbose output
./run-benchmarks.sh --verbose
```

#### Collect Metrics
```bash
# Generate report from latest results
./collect-metrics.sh

# Generate from specific results file
./collect-metrics.sh --results-file results/benchmark-20240101-120000.json

# Detailed report
./collect-metrics.sh --detailed
```

## Results Analysis & Reporting

### Report Structure

Generated reports include:

1. **Executive Summary**: High-level performance comparison
2. **Detailed Results**: Per-workload breakdown
3. **Concurrency Analysis**: Scaling behavior
4. **Resource Utilization**: CPU, memory, disk efficiency
5. **Protocol Analysis**: HTTP/1.1 vs HTTP/2 comparison
6. **Statistical Analysis**: Confidence intervals and significance
7. **Platform-Specific Metrics**: IOCP vs epoll/io_uring comparison

### Statistical Analysis

**Confidence Intervals**:
```python
import scipy.stats as stats

def calculate_confidence_interval(data, confidence=0.95):
    mean = np.mean(data)
    stderr = stats.sem(data)
    interval = stderr * stats.t.ppf((1 + confidence) / 2, len(data)-1)
    return (mean - interval, mean + interval)
```

**Outlier Detection**:
```python
def detect_outliers_iqr(data):
    q1 = np.percentile(data, 25)
    q3 = np.percentile(data, 75)
    iqr = q3 - q1
    lower_bound = q1 - 1.5 * iqr
    upper_bound = q3 + 1.5 * iqr
    return [x for x in data if x < lower_bound or x > upper_bound]
```

### Performance Index Calculation

**Composite Score**:
```python
def calculate_performance_score(results):
    # Normalize metrics (0-1 scale)
    throughput_score = normalize(results.throughput_mbps, 0, 1000)
    cpu_score = 1 - normalize(results.cpu_usage_percent, 0, 100)
    memory_score = 1 - normalize(results.memory_mb, 0, 1024)
    fragmentation_score = 1 - normalize(results.fragments, 0, 10)
    
    # Weighted average
    weights = [0.4, 0.2, 0.2, 0.2]  # throughput most important
    return sum(w * s for w, s in zip(weights, [
        throughput_score, cpu_score, memory_score, fragmentation_score
    ]))
```

## Platform-Specific Considerations

### Windows Native (IOCP)

**I/O Model**: I/O Completion Ports provide efficient asynchronous I/O

**Advantages**:
- Scalable to thousands of concurrent operations
- Minimal thread context switching
- Excellent for high-concurrency scenarios

**Considerations**:
- Pre-allocation via `SetFileValidData` requires admin privileges
- File system fragmentation can impact random write performance
- Antivirus software may interfere with file operations

**Optimizations**:
```powershell
# Disable real-time protection for benchmark directory
Add-MpPreference -ExclusionPath "E:\GithubProjects\fetchr\benchmarks"

# Set power plan to high performance
powercfg /setactive 8c5e7fda-e8bf-45a6-a5cc-a99ec9749392
```

### Linux Bare-Metal (epoll/io_uring)

**I/O Model**: epoll for edge-triggered I/O, io_uring for next-gen async I/O

**Advantages**:
- Zero-copy I/O with io_uring
- Efficient system call batching
- Excellent for high-throughput scenarios

**Considerations**:
- io_uring requires kernel 5.1+
- May require tuning of system limits
- File system choice impacts performance significantly

**Optimizations**:
```bash
# Increase file descriptor limits
ulimit -n 65536

# Enable io_uring (if available)
echo 1 | sudo tee /proc/sys/kernel/io_uring_enabled

# Tune TCP stack
sudo sysctl -w net.core.rmem_max=134217728
sudo sysctl -w net.core.wmem_max=134217728
sudo sysctl -w net.ipv4.tcp_rmem="4096 87380 67108864"
sudo sysctl -w net.ipv4.tcp_wmem="4096 65536 67108864"
```

## Best Practices

### Test Environment

1. **Isolated Environment**: Run benchmarks on dedicated test machine
2. **Consistent Hardware**: Use same hardware for comparative tests
3. **Stable Power**: Ensure consistent power management settings
4. **Minimal Background**: Close unnecessary applications and services
5. **Thermal Throttling**: Monitor CPU temperature to avoid throttling

### Test Execution

1. **Warm-up Runs**: Execute 1-2 warm-up iterations before data collection
2. **Random Order**: Randomize test order to avoid systematic bias
3. **Sufficient Iterations**: Minimum 3 iterations per configuration
4. **Cooldown Periods**: Allow system to stabilize between tests
5. **Result Validation**: Verify file integrity after each test

### Data Analysis

1. **Statistical Significance**: Use appropriate statistical tests
2. **Outlier Handling**: Document and justify outlier treatment
3. **Confidence Intervals**: Report uncertainty in measurements
4. **Reproducibility**: Document all configuration parameters
5. **Contextual Interpretation**: Consider real-world implications

## Troubleshooting

### Common Issues

**Mock Server Won't Start**:
```bash
# Check port availability
netstat -an | grep 8080  # Linux
netstat -an | findstr 8080  # Windows

# Kill existing process
killall fetchr-mock-server  # Linux
taskkill /F /IM fetchr-mock-server.exe  # Windows
```

**Traffic Control Not Working**:
```bash
# Linux: Check kernel module
lsmod | grep sch_netem

# Windows: Verify Clumsy filter
# Ensure filter matches loopback traffic
```

**Permission Errors**:
```bash
# Linux: Fix file permissions
sudo chmod +x scripts/linux/*.sh

# Windows: Run PowerShell as Administrator
# Some features require admin privileges
```

**Inconsistent Results**:
1. Check for background processes
2. Verify thermal throttling isn't occurring
3. Ensure power management is set to high performance
4. Run more iterations to smooth out variability
5. Check for disk activity from other processes

### Performance Degradation

**Sudden Performance Drop**:
1. Check thermal throttling (CPU/GPU temperature)
2. Verify no background antivirus scans
3. Check for network interface saturation
4. Monitor disk queue depth
5. Verify sufficient available RAM

**Gradual Performance Degradation**:
1. Check for memory leaks in benchmark tools
2. Monitor disk fragmentation buildup
3. Verify thermal throttling over extended runs
4. Check for background process accumulation
5. Monitor system resource exhaustion

## Contributing

When adding new workloads or metrics:

1. Update workload configuration files in `workloads/`
2. Add metric collection logic to platform scripts
3. Update report template in `reports/template.md`
4. Document methodology in this guide
5. Add examples to README.md

## License

MIT License - See parent repository for details.
