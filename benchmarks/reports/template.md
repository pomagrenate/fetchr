# Fetchr Performance Benchmark Report

**Date:** {{DATE}}  
**Platform:** {{PLATFORM}}  
**Test Environment:** {{TEST_ENVIRONMENT}}  
**Configuration:** {{CONFIGURATION}}

## Executive Summary

### Performance Overview

| Engine | Avg Throughput (MB/s) | Peak Memory (MB) | CPU/GB | Fragments | Success Rate | Overall Score |
|--------|------------------------|------------------|---------|-----------|--------------|---------------|
{{EXECUTIVE_SUMMARY_TABLE}}

### Key Findings

- **🏆 Top Performer:** {{TOP_PERFORMER}} ({{TOP_PERFORMANCE_METRIC}})
- **⚡ Most Efficient:** {{MOST_EFFICIENT}} ({{EFFICIENCY_METRIC}})
- **💾 Least Fragmented:** {{LEAST_FRAGMENTED}} ({{FRAGMENTATION_METRIC}})
- **📊 Best Concurrency Scaling:** {{BEST_SCALING}} ({{SCALING_METRIC}})

## Detailed Results

### 1. High-Bandwidth High-Latency Saturation (LFN)

**Test Conditions:** 50ms latency, 0.2% packet loss, 1 Gbps simulation

| Engine | Concurrency | Throughput (MB/s) | CPU (%) | Memory (MB) | Fragments | Status |
|--------|-------------|-------------------|---------|-------------|-----------|--------|
{{LFN_RESULTS_TABLE}}

**Analysis:**
{{LFN_ANALYSIS}}

### 2. Extreme Disk Pre-allocation & Non-Sequential Assembly

**Test Conditions:** 5GB/20GB/50GB files, NVMe SSD, random write patterns

| Engine | File Size | Throughput (MB/s) | Fragments | Write Amplification | Pre-allocation Time (ms) | Status |
|--------|-----------|-------------------|-----------|---------------------|--------------------------|--------|
{{DISK_RESULTS_TABLE}}

**Analysis:**
{{DISK_ANALYSIS}}

### 3. Slow Connection Stalling & Dynamic Resegmentation

**Test Conditions:** 1 chunk throttled to 10 KB/s, 8 workers, adaptive scheduling

| Engine | Adaptive Resplitting | Worker Utilization (%) | Tail Chunk Delay (%) | Overall Time (s) | Ideal Time (s) | Efficiency (%) | Status |
|--------|---------------------|------------------------|---------------------|------------------|-----------------|----------------|--------|
{{TAIL_RESULTS_TABLE}}

**Analysis:**
{{TAIL_ANALYSIS}}

### 4. Batch Small-File High-Concurrency Ingestion

**Test Conditions:** 10,000 files (10-500 KB), HTTP/1.1 & HTTP/2, 16/32 concurrency

| Engine | Protocol | Files/Second | Connection Reuse (%) | Protocol Overhead (%) | Scheduling Overhead (ms) | Status |
|--------|----------|--------------|----------------------|----------------------|-------------------------|--------|
{{SMALL_FILE_RESULTS_TABLE}}

**Analysis:**
{{SMALL_FILE_ANALYSIS}}

### 5. Baseline Performance

**Test Conditions:** No network degradation, standard concurrency

| Engine | File Size | Throughput (MB/s) | CPU (%) | Memory (MB) | Duration (s) | Status |
|--------|-----------|-------------------|---------|-------------|--------------|--------|
{{BASELINE_RESULTS_TABLE}}

**Analysis:**
{{BASELINE_ANALYSIS}}

## Concurrency Scaling Analysis

### Throughput vs Concurrency

{{CONCURRENCY_SCALING_CHART}}

| Concurrency | fetchr (MB/s) | aria2 (MB/s) | curl (MB/s) | axel (MB/s) |
|-------------|---------------|---------------|-------------|-------------|
{{CONCURRENCY_TABLE}}

**Analysis:**
{{CONCURRENCY_ANALYSIS}}

## Resource Utilization Analysis

### CPU Efficiency

{{CPU_EFFICIENCY_CHART}}

| Engine | Avg CPU (%) | CPU/GB | Efficiency Score |
|--------|-------------|--------|------------------|
{{CPU_EFFICIENCY_TABLE}}

### Memory Efficiency

{{MEMORY_EFFICIENCY_CHART}}

| Engine | Avg Memory (MB) | Memory/GB | Efficiency Score |
|--------|-----------------|-----------|-------------------|
{{MEMORY_EFFICIENCY_TABLE}}

### File System Impact

{{FRAGMENTATION_CHART}}

| Engine | Avg Fragments | Fragmentation Score | Write Amplification |
|--------|---------------|---------------------|---------------------|
{{FRAGMENTATION_TABLE}}

## Network Protocol Analysis

### HTTP/1.1 vs HTTP/2 Performance

{{HTTP_PROTOCOL_CHART}}

| Engine | HTTP/1.1 Throughput (MB/s) | HTTP/2 Throughput (MB/s) | Improvement (%) |
|--------|---------------------------|--------------------------|-----------------|
{{HTTP_PROTOCOL_TABLE}}

### Connection Pooling Efficiency

{{CONNECTION_POOLING_CHART}}

| Engine | Connection Reuse (%) | Pool Efficiency | Avg Connections |
|--------|----------------------|------------------|-----------------|
{{CONNECTION_POOLING_TABLE}}

## Platform-Specific Analysis

### Windows Native (IOCP)

**I/O Model:** I/O Completion Ports  
**File System:** NTFS  
**Pre-allocation:** SetFileValidData

{{WINDOWS_SPECIFIC_METRICS}}

### Linux Bare-Metal (epoll/io_uring)

**I/O Model:** epoll/io_uring  
**File System:** ext4/XFS  
**Pre-allocation:** fallocate

{{LINUX_SPECIFIC_METRICS}}

## Statistical Analysis

### Confidence Intervals (95%)

{{CONFIDENCE_INTERVAL_CHART}}

| Engine | Metric | Mean | Std Dev | Min | Max | 95% CI |
|--------|--------|------|---------|-----|-----|--------|
{{STATISTICAL_TABLE}}

### Outlier Detection

{{OUTLIER_ANALYSIS}}

## Recommendations

### For fetchr Development

{{FETCHR_RECOMMENDATIONS}}

### For Users

{{USER_RECOMMENDATIONS}}

### For Further Testing

{{FURTHER_TESTING_RECOMMENDATIONS}}

## Methodology

### Test Environment

**Hardware:**
- CPU: {{CPU_INFO}}
- RAM: {{RAM_INFO}}
- Storage: {{STORAGE_INFO}}
- Network: {{NETWORK_INFO}}

**Software:**
- OS: {{OS_INFO}}
- Rust Version: {{RUST_VERSION}}
- fetchr Version: {{FETCHR_VERSION}}
- Competitor Versions: {{COMPETITOR_VERSIONS}}

### Test Configuration

**Workload Parameters:**
- Iterations per test: {{ITERATIONS}}
- Warm-up runs: {{WARMUP_RUNS}}
- Cooldown between runs: {{COOLDOWN_SECONDS}}
- Timeout per test: {{TIMEOUT_SECONDS}}

**Network Simulation:**
- Windows: Clumsy with {{CLUMSY_CONFIG}}
- Linux: tc netem with {{TC_CONFIG}}

**Metrics Collection:**
- Windows: PowerShell performance counters, Sysinternals tools
- Linux: perf stat, filefrag, /proc metrics

### Success Criteria

{{SUCCESS_CRITERIA}}

## Appendix

### Raw Data

{{RAW_DATA_LINK}}

### Test Logs

{{TEST_LOGS_LINK}}

### Configuration Files

{{CONFIG_FILES_LINK}}

---
*Report generated by Fetchr Benchmark Framework*  
*Framework Version: {{FRAMEWORK_VERSION}}*  
*Generated: {{GENERATION_TIMESTAMP}}*
