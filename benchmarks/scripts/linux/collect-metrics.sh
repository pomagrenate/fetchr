#!/bin/bash
# collect-metrics.sh
# Metrics collection and report generation for Linux benchmarks

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$(dirname "$(dirname "$SCRIPT_DIR")")" && pwd)"

# Parse arguments
RESULTS_FILE=""
OUTPUT_DIR=""
DETAILED=false

while [[ $# -gt 0 ]]; do
    case $1 in
        --results-file)
            RESULTS_FILE="$2"
            shift 2
            ;;
        --output-dir)
            OUTPUT_DIR="$2"
            shift 2
            ;;
        --detailed)
            DETAILED=true
            shift
            ;;
        --help)
            echo "Usage: $0 [OPTIONS]"
            echo "Options:"
            echo "  --results-file PATH    Path to results JSON file"
            echo "  --output-dir PATH      Directory for reports (default: from config)"
            echo "  --detailed             Include detailed results in report"
            echo "  --help                 Show this help"
            exit 0
            ;;
        *)
            echo "Unknown option: $1"
            exit 1
            ;;
    esac
done

# Load configuration
CONFIG_FILE="$SCRIPT_DIR/benchmark-config.json"
if [ -f "$CONFIG_FILE" ]; then
    CONFIG=$(cat "$CONFIG_FILE")
    DEFAULT_RESULTS_DIR=$(echo "$CONFIG" | jq -r '.ResultsDir')
    DEFAULT_REPORTS_DIR=$(echo "$CONFIG" | jq -r '.ReportsDir')
else
    DEFAULT_RESULTS_DIR="$REPO_ROOT/benchmarks/results"
    DEFAULT_REPORTS_DIR="$REPO_ROOT/benchmarks/reports"
fi

# Auto-detect latest results file if not specified
if [ -z "$RESULTS_FILE" ]; then
    RESULTS_FILE=$(ls -t "$DEFAULT_RESULTS_DIR"/benchmark-*.json 2>/dev/null | head -1)
    
    if [ -n "$RESULTS_FILE" ]; then
        echo "Using latest results file: $RESULTS_FILE"
    else
        echo "❌ No results files found in $DEFAULT_RESULTS_DIR"
        exit 1
    fi
fi

if [ ! -f "$RESULTS_FILE" ]; then
    echo "❌ Results file not found: $RESULTS_FILE"
    exit 1
fi

# Set output directory
if [ -z "$OUTPUT_DIR" ]; then
    OUTPUT_DIR="$DEFAULT_REPORTS_DIR"
fi

mkdir -p "$OUTPUT_DIR"

echo "📊 Collecting metrics from: $RESULTS_FILE"
echo "Output directory: $OUTPUT_DIR"

# Load results
RESULTS=$(cat "$RESULTS_FILE")
TOTAL_RUNS=$(echo "$RESULTS" | jq 'length')

if [ "$TOTAL_RUNS" -eq 0 ]; then
    echo "❌ No results found in file"
    exit 1
fi

echo "✓ Loaded $TOTAL_RUNS benchmark results"

# Calculate aggregate metrics by engine
ENGINE_METRICS=$(echo "$RESULTS" | jq -r '
    group_by(.engine) | map({
        engine: .[0].engine,
        total_runs: length,
        successful_runs: [ .[] | select(.success == true) ] | length,
        failed_runs: [ .[] | select(.success == false) ] | length,
        success_rate: if length > 0 then (([ .[] | select(.success == true) ] | length / length) * 100) else 0 end,
        avg_throughput_mbps: ([ .[] | select(.success == true) | .throughput_mbps ] | add / length),
        max_throughput_mbps: ([ .[] | select(.success == true) | .throughput_mbps ] | max),
        min_throughput_mbps: ([ .[] | select(.success == true) | .throughput_mbps ] | min),
        throughput_stddev: (
            if ([ .[] | select(.success == true) ] | length) > 1 then
                (mean = ([ .[] | select(.success == true) | .throughput_mbps ] | add / length);
                variance = ([ .[] | select(.success == true) | .throughput_mbps ] | map((. - mean) | . * .) | add / length);
                (variance | sqrt))
            else 0 end
        ),
        avg_cpu_usage_percent: ([ .[] | select(.success == true) | .cpu_usage_percent ] | add / length),
        avg_memory_mb: ([ .[] | select(.success == true) | .peak_memory_mb ] | add / length),
        avg_fragments: ([ .[] | select(.success == true) | .fragments ] | map(select(. != null)) | add / length),
        avg_duration_seconds: ([ .[] | select(.success == true) | .duration_seconds ] | add / length),
        total_gb: ([ .[] | select(.success == true) | .file_size_bytes ] | add / 1024 / 1024 / 1024),
        cpu_cost_per_gb: (
            total_gb = ([ .[] | select(.success == true) | .file_size_bytes ] | add / 1024 / 1024 / 1024);
            avg_cpu = ([ .[] | select(.success == true) | .cpu_usage_percent ] | add / length);
            if total_gb > 0 then avg_cpu / total_gb else 0 end
        )
    })
')

# Calculate metrics by connection count
CONNECTION_METRICS=$(echo "$RESULTS" | jq -r '
    [ .[] | select(.success == true) ] | group_by(.connections) | map({
        connections: .[0].connections,
        avg_throughput_mbps: (map(.throughput_mbps) | add / length),
        avg_cpu_usage_percent: (map(.cpu_usage_percent) | add / length),
        avg_memory_mb: (map(.peak_memory_mb) | add / length),
        runs: length
    })
')

# Generate Markdown report
TIMESTAMP=$(date +"%Y%m%d-%H%M%S")
REPORT_FILE="$OUTPUT_DIR/benchmark-report-$TIMESTAMP.md"

cat > "$REPORT_FILE" << 'EOF'
# Fetchr Benchmark Report

**Generated:** DATE_PLACEHOLDER  
**Results File:** RESULTS_FILE_PLACEHOLDER  
**Total Runs:** TOTAL_RUNS_PLACEHOLDER

## Executive Summary

| Engine | Success Rate | Avg Throughput (MB/s) | Avg CPU (%) | Avg Memory (MB) | Avg Fragments | CPU Cost/GB |
|--------|--------------|------------------------|-------------|-----------------|---------------|-------------|
EXECUTIVE_SUMMARY_TABLE

## Detailed Engine Performance

### Throughput Analysis

| Engine | Avg (MB/s) | Max (MB/s) | Min (MB/s) | Std Dev | Runs |
|--------|------------|------------|------------|---------|------|
THROUGHPUT_TABLE

### Resource Utilization

| Engine | Avg CPU (%) | Avg Memory (MB) | Avg Duration (s) | CPU Cost/GB |
|--------|-------------|-----------------|------------------|-------------|
RESOURCE_TABLE

### File System Fragmentation

| Engine | Avg Fragments | Note |
|--------|---------------|------|
FRAGMENTATION_TABLE

## Concurrency Scaling Analysis

| Connections | Avg Throughput (MB/s) | Avg CPU (%) | Avg Memory (MB) | Runs |
|-------------|------------------------|-------------|-----------------|------|
CONNECTION_TABLE

## Success Rate Analysis

| Engine | Total Runs | Successful | Failed | Success Rate |
|--------|------------|------------|--------|-------------|
SUCCESS_RATE_TABLE
EOF

# Replace placeholders
sed -i "s|DATE_PLACEHOLDER|$(date -Iseconds)|" "$REPORT_FILE"
sed -i "s|RESULTS_FILE_PLACEHOLDER|$RESULTS_FILE|" "$REPORT_FILE"
sed -i "s|TOTAL_RUNS_PLACEHOLDER|$TOTAL_RUNS|" "$REPORT_FILE"

# Generate tables
EXECUTIVE_SUMMARY_TABLE=$(echo "$ENGINE_METRICS" | jq -r 'sort_by(-.avg_throughput_mbps) | .[] | "| \(.engine) | \(.success_rate | floor)% | \(.avg_throughput_mbps) | \(.avg_cpu_usage_percent) | \(.avg_memory_mb) | \(.avg_fragments // "N/A") | \(.cpu_cost_per_gb) |"')
sed -i "s|EXECUTIVE_SUMMARY_TABLE|$EXECUTIVE_SUMMARY_TABLE|" "$REPORT_FILE"

THROUGHPUT_TABLE=$(echo "$ENGINE_METRICS" | jq -r 'sort_by(-.avg_throughput_mbps) | .[] | "| \(.engine) | \(.avg_throughput_mbps) | \(.max_throughput_mbps) | \(.min_throughput_mbps) | \(.throughput_stddev) | \(.successful_runs) |"')
sed -i "s|THROUGHPUT_TABLE|$THROUGHPUT_TABLE|" "$REPORT_FILE"

RESOURCE_TABLE=$(echo "$ENGINE_METRICS" | jq -r 'sort_by(.avg_cpu_usage_percent) | .[] | "| \(.engine) | \(.avg_cpu_usage_percent) | \(.avg_memory_mb) | \(.avg_duration_seconds) | \(.cpu_cost_per_gb) |"')
sed -i "s|RESOURCE_TABLE|$RESOURCE_TABLE|" "$REPORT_FILE"

FRAGMENTATION_TABLE=$(echo "$ENGINE_METRICS" | jq -r 'map(.avg_fragments = if .avg_fragments then .avg_fragments else 999 end) | sort_by(.avg_fragments) | .[] | "| \(.engine) | \(.avg_fragments // "N/A") | \((if .avg_fragments == 1 then "Optimal" elif .avg_fragments > 1 then "Fragmented" else "Not measured" end)) |"')
sed -i "s|FRAGMENTATION_TABLE|$FRAGMENTATION_TABLE|" "$REPORT_FILE"

CONNECTION_TABLE=$(echo "$CONNECTION_METRICS" | jq -r 'sort_by(.connections) | .[] | "| \(.connections) | \(.avg_throughput_mbps) | \(.avg_cpu_usage_percent) | \(.avg_memory_mb) | \(.runs) |"')
sed -i "s|CONNECTION_TABLE|$CONNECTION_TABLE|" "$REPORT_FILE"

SUCCESS_RATE_TABLE=$(echo "$ENGINE_METRICS" | jq -r '.[] | "| \(.engine) | \(.total_runs) | \(.successful_runs) | \(.failed_runs) | \(.success_rate | floor)% |"')
sed -i "s|SUCCESS_RATE_TABLE|$SUCCESS_RATE_TABLE|" "$REPORT_FILE"

# Add detailed results if requested
if [ "$DETAILED" = true ]; then
    cat >> "$REPORT_FILE" << 'EOF'

## Detailed Results

| Engine | Iteration | Connections | File Size (MB) | Duration (s) | Throughput (MB/s) | CPU (%) | Memory (MB) | Fragments | Status |
|--------|-----------|-------------|----------------|--------------|-------------------|---------|-------------|-----------|--------|
DETAILED_RESULTS_TABLE
EOF

    DETAILED_RESULTS_TABLE=$(echo "$RESULTS" | jq -r 'sort_by(.engine, .iteration, .connections) | .[] | "| \(.engine) | \(.iteration) | \(.connections) | \(.file_size_bytes / 1024 / 1024) | \(.duration_seconds) | \(.throughput_mbps) | \(.cpu_usage_percent) | \(.peak_memory_mb) | \(.fragments // "N/A") | \(if .success then "✓" else "✗" end) |"')
    sed -i "s|DETAILED_RESULTS_TABLE|$DETAILED_RESULTS_TABLE|" "$REPORT_FILE"
fi

# Add methodology section
cat >> "$REPORT_FILE" << 'EOF'

## Methodology

### Test Environment
- **Platform:** Linux Bare-Metal
- **I/O Model:** epoll/io_uring
- **File System:** ext4/XFS
- **Network:** Loopback with controlled latency/loss

### Metrics Collected
- **Throughput:** Average data transfer rate in MB/s
- **CPU Usage:** Processor time percentage during download
- **Memory:** Peak RSS memory in MB
- **Fragmentation:** Physical file fragment count (via filefrag)
- **CPU Cost/GB:** CPU time required per GB of data transferred

### Test Configuration
- **Iterations:** See individual results
- **Mock Server:** MOCK_SERVER_PLACEHOLDER
- **Network Conditions:** Varied by workload (see workload configs)

## Conclusions

CONCLUSIONS_PLACEHOLDER

---
*Generated by Fetchr Benchmark Framework*
EOF

# Replace remaining placeholders
sed -i "s|MOCK_SERVER_PLACEHOLDER|$(echo "$CONFIG" | jq -r '.MockServerAddress')|" "$REPORT_FILE"

# Generate conclusions
TOP_PERFORMER=$(echo "$ENGINE_METRICS" | jq -r 'sort_by(-.avg_throughput_mbps)[0].engine')
MOST_EFFICIENT=$(echo "$ENGINE_METRICS" | jq -r 'sort_by(.cpu_cost_per_gb)[0].engine')
LEAST_FRAGMENTED=$(echo "$ENGINE_METRICS" | jq -r 'map(select(.avg_fragments != null)) | sort_by(.avg_fragments)[0].engine // "N/A"')

CONCLUSIONS="- **Highest Throughput:** $TOP_PERFORMER ($(echo "$ENGINE_METRICS" | jq -r "map(select(.engine == \"$TOP_PERFORMER\"))[0].avg_throughput_mbps") MB/s)
- **Most CPU Efficient:** $MOST_EFFICIENT ($(echo "$ENGINE_METRICS" | jq -r "map(select(.engine == \"$MOST_EFFICIENT\"))[0].cpu_cost_per_gb") CPU/GB)"

if [ "$LEAST_FRAGMENTED" != "N/A" ]; then
    CONCLUSIONS="$CONCLUSIONS
- **Least Fragmented:** $LEAST_FRAGMENTED ($(echo "$ENGINE_METRICS" | jq -r "map(select(.engine == \"$LEAST_FRAGMENTED\"))[0].avg_fragments") fragments)"
else
    CONCLUSIONS="$CONCLUSIONS
- **Fragmentation:** Not measured for any engine"
fi

sed -i "s|CONCLUSIONS_PLACEHOLDER|$CONCLUSIONS|" "$REPORT_FILE"

echo "✅ Report generated: $REPORT_FILE"

# Also generate CSV for data analysis
CSV_FILE="${REPORT_FILE%.md}.csv"
echo "$ENGINE_METRICS" | jq -r 'map(del(.total_gb)) | (.[0] | keys) as $keys | $keys | @csv, .[] | [.[$keys[]]] | @csv' > "$CSV_FILE"
echo "✅ CSV export: $CSV_FILE"

# Generate JSON summary
JSON_SUMMARY=$(cat << EOF
{
  "generated_at": "$(date -Iseconds)",
  "results_file": "$RESULTS_FILE",
  "total_runs": $TOTAL_RUNS,
  "engine_metrics": $ENGINE_METRICS,
  "connection_metrics": $CONNECTION_METRICS,
  "top_performer": "$TOP_PERFORMER",
  "most_efficient": "$MOST_EFFICIENT"
}
EOF
)

JSON_FILE="${REPORT_FILE%.md}-summary.json"
echo "$JSON_SUMMARY" > "$JSON_FILE"
echo "✅ JSON summary: $JSON_FILE"

echo ""
echo "📊 Metrics collection complete!"
echo "View the detailed report: $REPORT_FILE"

# Display summary table
echo ""
echo "📈 Quick Summary:"
echo "$ENGINE_METRICS" | jq -r 'sort_by(-.avg_throughput_mbps) | .[] | ["\(.engine)", "\(.success_rate)%", "\(.avg_throughput_mbps)", "\(.avg_cpu_usage_percent)", "\(.avg_memory_mb)"] | @tsv' | column -t -s $'\t'
