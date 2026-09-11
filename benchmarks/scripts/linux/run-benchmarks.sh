#!/bin/bash
# run-benchmarks.sh
# Main benchmark execution script for Linux Bare-Metal environment

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$(dirname "$(dirname "$SCRIPT_DIR")")" && pwd)"

# Parse arguments
WORKLOAD="all"
ENGINE="all"
ITERATIONS=3
NO_CLEANUP=false
VERBOSE=false

while [[ $# -gt 0 ]]; do
    case $1 in
        --workload)
            WORKLOAD="$2"
            shift 2
            ;;
        --engine)
            ENGINE="$2"
            shift 2
            ;;
        --iterations)
            ITERATIONS="$2"
            shift 2
            ;;
        --no-cleanup)
            NO_CLEANUP=true
            shift
            ;;
        --verbose)
            VERBOSE=true
            shift
            ;;
        --help)
            echo "Usage: $0 [OPTIONS]"
            echo "Options:"
            echo "  --workload {all,lfn,disk,tail,small,baseline}  Workload to run (default: all)"
            echo "  --engine {fetchr,aria2,curl,axel,all}         Engine to test (default: all)"
            echo "  --iterations N                                Number of iterations (default: 3)"
            echo "  --no-cleanup                                   Keep downloaded files"
            echo "  --verbose                                      Show detailed output"
            echo "  --help                                         Show this help"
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
if [ ! -f "$CONFIG_FILE" ]; then
    echo "❌ Benchmark configuration not found. Run setup-environment.sh first."
    exit 1
fi

CONFIG=$(cat "$CONFIG_FILE")

if [ "$VERBOSE" = true ]; then
    echo "📋 Benchmark Configuration:"
    echo "$CONFIG" | jq '.'
fi

# Extract config values
MOCK_SERVER_ADDR=$(echo "$CONFIG" | jq -r '.MockServerAddress')
RESULTS_DIR=$(echo "$CONFIG" | jq -r '.ResultsDir')
FETCHR_PATH=$(echo "$CONFIG" | jq -r '.FetchrPath')
MOCK_SERVER_PATH=$(echo "$CONFIG" | jq -r '.MockServerPath')
USE_PERF=$(echo "$CONFIG" | jq -r '.UsePerf')
USE_FILEFRAG=$(echo "$CONFIG" | jq -r '.UseFilefrag')

# Results tracking
TIMESTAMP=$(date +"%Y%m%d-%H%M%S")
RESULTS_FILE="$RESULTS_DIR/benchmark-$TIMESTAMP.json"
RESULTS_JSON="[]"

# Engine configurations
declare -A ENGINE_COMMANDS
ENGINE_COMMANDS[fetchr]="$FETCHR_PATH -o OUTPUT -c CONNECTIONS --no-adaptive --no-resume URL"
ENGINE_COMMANDS[aria2]="aria2c -x CONNECTIONS -s CONNECTIONS -d DIR -o FILE URL"
ENGINE_COMMANDS[curl]="curl -L -o OUTPUT URL"
ENGINE_COMMANDS[axel]="axel -n CONNECTIONS -o OUTPUT URL"

# Workload definitions
declare -A WORKLOAD_CONFIGS
WORKLOAD_CONFIGS[lfn]='{"name":"High-Bandwidth High-Latency Saturation","files":["100MB.bin","1GB.bin"],"latency_ms":50,"loss_rate":0.002,"connections":[4,8,16,32],"description":"Long Fat Network simulation with TCP window saturation"}'
WORKLOAD_CONFIGS[disk]='{"name":"Extreme Disk Pre-allocation","files":["5GB.bin"],"latency_ms":0,"loss_rate":0.0,"connections":[8,16],"description":"Non-sequential chunk assembly and fragmentation analysis"}'
WORKLOAD_CONFIGS[tail]='{"name":"Slow Connection Stalling","files":["100MB.bin"],"latency_ms":0,"loss_rate":0.0,"connections":[8],"adaptive_throttle":true,"throttle_chunks":"0","throttle_speed":10000,"description":"Dynamic re-segmentation under degraded conditions"}'
WORKLOAD_CONFIGS[small]='{"name":"Batch Small-File Ingestion","files":["small_*.bin"],"latency_ms":10,"loss_rate":0.001,"connections":[16,32],"description":"HTTP connection pooling and multiplexing efficiency"}'
WORKLOAD_CONFIGS[baseline]='{"name":"Baseline Performance","files":["10MB.bin","100MB.bin"],"latency_ms":0,"loss_rate":0.0,"connections":[4],"description":"Baseline performance without network degradation"}'

# Function to start mock server
start_mock_server() {
    local latency_ms=$1
    local loss_rate=$2
    local adaptive_throttle=$3
    local throttle_chunks=$4
    local throttle_speed=$5
    
    echo "🚀 Starting mock server..."
    
    local args="--bind $MOCK_SERVER_ADDR --latency-ms $latency_ms --loss-rate $loss_rate"
    
    if [ "$adaptive_throttle" = "true" ]; then
        args="$args --adaptive-throttle --throttle-chunks $throttle_chunks --throttle-speed $throttle_speed"
    fi
    
    $MOCK_SERVER_PATH $args > /dev/null 2>&1 &
    local pid=$!
    
    # Wait for server to be ready
    sleep 2
    
    # Check if server is responsive
    if curl -s "http://$MOCK_SERVER_ADDR/health" > /dev/null; then
        echo "✓ Mock server ready at http://$MOCK_SERVER_ADDR (PID: $pid)"
        echo $pid
    else
        echo "❌ Failed to start mock server"
        kill $pid 2>/dev/null || true
        exit 1
    fi
}

# Function to stop mock server
stop_mock_server() {
    local pid=$1
    
    if [ -n "$pid" ] && kill -0 $pid 2>/dev/null; then
        echo "🛑 Stopping mock server (PID: $pid)..."
        kill $pid
        wait $pid 2>/dev/null || true
        echo "✓ Mock server stopped"
    fi
}

# Function to get system metrics
get_system_metrics() {
    local pid=$1
    
    local metrics=$(cat << EOF
{
  "timestamp": "$(date -Iseconds)",
  "process_id": $pid,
  "working_set_mb": $(ps -o rss= -p $pid | awk '{print $1/1024}'),
  "cpu_time": $(ps -o cputime= -p $pid | awk -F: '{print $1*3600 + $2*60 + $3}')
}
EOF
)
    
    echo "$metrics"
}

# Function to measure file fragmentation
measure_fragmentation() {
    local file_path=$1
    
    if [ "$USE_FILEFRAG" = "true" ] && command -v filefrag &> /dev/null; then
        if [ -f "$file_path" ]; then
            local output=$(filefrag -v "$file_path" 2>/dev/null)
            if echo "$output" | grep -q "extents found"; then
                echo "$output" | grep -oP '\d+(?= extents found)' || echo "0"
            else
                echo "0"
            fi
        else
            echo "null"
        fi
    else
        echo "null"
    fi
}

# Function to run perf stat
run_perf_stat() {
    local command=$1
    local output_file=$2
    
    if [ "$USE_PERF" = "true" ] && command -v perf &> /dev/null; then
        local perf_output=$(perf stat -e cycles,instructions,cache-references,cache-misses,context-switches,page-faults $command 2>&1)
        
        # Parse perf output
        local cycles=$(echo "$perf_output" | grep "cycles" | awk '{print $1}' | tr -d ',')
        local instructions=$(echo "$perf_output" | grep "instructions" | awk '{print $1}' | tr -d ',')
        local cache_misses=$(echo "$perf_output" | grep "cache-misses" | awk '{print $1}' | tr -d ',')
        local context_switches=$(echo "$perf_output" | grep "context-switches" | awk '{print $1}' | tr -d ',')
        local page_faults=$(echo "$perf_output" | grep "page-faults" | awk '{print $1}' | tr -d ',')
        
        cat << EOF
{
  "cycles": $cycles,
  "instructions": $instructions,
  "cache_misses": $cache_misses,
  "context_switches": $context_switches,
  "page_faults": $page_faults
}
EOF
    else
        echo "null"
    fi
}

# Function to run benchmark
run_benchmark() {
    local engine_name=$1
    local url=$2
    local output_file=$3
    local connections=$4
    local iteration=$5
    
    echo ""
    echo "📊 Running $engine_name (iteration $iteration, connections: $connections)..."
    
    local command_template="${ENGINE_COMMANDS[$engine_name]}"
    
    # Check if engine is available
    if [ "$engine_name" != "fetchr" ]; then
        local binary=$(echo "$command_template" | awk '{print $1}')
        if ! command -v "$binary" &> /dev/null; then
            echo "⚠ Engine $engine_name not available, skipping"
            return
        fi
    fi
    
    # Prepare command
    local dir=$(dirname "$output_file")
    local file=$(basename "$output_file")
    
    local command=$(echo "$command_template" | sed "s|URL|$url|g" | sed "s|OUTPUT|$output_file|g" | sed "s|DIR|$dir|g" | sed "s|FILE|$file|g" | sed "s|CONNECTIONS|$connections|g")
    
    # Clean up existing file
    [ -f "$output_file" ] && rm -f "$output_file"
    
    # Collect initial metrics
    local initial_metrics=$(get_system_metrics $$)
    local start_time=$(date +%s.%N)
    
    # Run the download
    local output=""
    local exit_code=0
    
    if [ "$VERBOSE" = true ]; then
        eval "$command"
        exit_code=$?
    else
        output=$(eval "$command" 2>&1)
        exit_code=$?
    fi
    
    local end_time=$(date +%s.%N)
    local duration=$(echo "$end_time - $start_time" | bc)
    
    # Collect final metrics
    local final_metrics=$(get_system_metrics $$)
    
    # Verify file
    local file_exists=false
    local file_size=0
    if [ -f "$output_file" ]; then
        file_exists=true
        file_size=$(stat -c%s "$output_file")
    fi
    
    # Calculate metrics
    local throughput_mbps=0
    if [ "$(echo "$duration > 0" | bc)" -eq 1 ] && [ "$file_size" -gt 0 ]; then
        throughput_mbps=$(echo "scale=2; ($file_size / 1024 / 1024) / $duration" | bc)
    fi
    
    local cpu_usage=0
    local memory_delta_mb=0
    
    # Parse metrics
    local initial_cpu=$(echo "$initial_metrics" | jq -r '.cpu_time')
    local final_cpu=$(echo "$final_metrics" | jq -r '.cpu_time')
    local initial_mem=$(echo "$initial_metrics" | jq -r '.working_set_mb')
    local final_mem=$(echo "$final_metrics" | jq -r '.working_set_mb')
    
    if [ "$(echo "$duration > 0" | bc)" -eq 1 ]; then
        cpu_usage=$(echo "scale=2; (($final_cpu - $initial_cpu) / $duration) * 100" | bc)
    fi
    
    memory_delta_mb=$(echo "scale=2; $final_mem - $initial_mem" | bc)
    
    # Analyze fragmentation
    local fragments=$(measure_fragmentation "$output_file")
    
    # Create result JSON
    local result=$(cat << EOF
{
  "engine": "$engine_name",
  "iteration": $iteration,
  "connections": $connections,
  "url": "$url",
  "output_file": "$output_file",
  "file_exists": $file_exists,
  "file_size_bytes": $file_size,
  "duration_seconds": $(echo "scale=3; $duration" | bc),
  "throughput_mbps": $throughput_mbps,
  "exit_code": $exit_code,
  "success": $([ $exit_code -eq 0 ] && [ "$file_exists" = true ] && echo "true" || echo "false"),
  "cpu_usage_percent": $cpu_usage,
  "memory_delta_mb": $memory_delta_mb,
  "peak_memory_mb": $final_mem,
  "fragments": $fragments,
  "timestamp": "$(date -Iseconds)",
  "output": $([ "$VERBOSE" = true ] && echo "$(echo "$output" | jq -Rs .)" || echo "null")
}
EOF
)
    
    if [ "$(echo "$result" | jq -r '.success')" = "true" ]; then
        echo "✓ Success: $throughput_mbps MB/s in $(echo "scale=2; $duration" | bc)s"
    else
        echo "✗ Failed: Exit code $exit_code"
        [ "$VERBOSE" = true ] && echo "$output"
    fi
    
    # Add to results
    RESULTS_JSON=$(echo "$RESULTS_JSON" | jq --argjson new_result "$result" '. += [$new_result]')
    
    # Save intermediate results
    echo "$RESULTS_JSON" > "$RESULTS_FILE"
    
    # Cleanup between iterations
    if [ "$NO_CLEANUP" = false ] && [ -f "$output_file" ]; then
        rm -f "$output_file"
    fi
    
    # Small delay between iterations
    sleep 2
}

# Function to select engines
select_engines() {
    if [ "$ENGINE" = "all" ]; then
        echo "fetchr aria2 curl axel"
    else
        echo "$ENGINE"
    fi
}

# Function to select workloads
select_workloads() {
    if [ "$WORKLOAD" = "all" ]; then
        echo "lfn disk tail small baseline"
    else
        echo "$WORKLOAD"
    fi
}

# Main execution
echo "🚀 Starting fetchr benchmark suite"
echo "Workload: $WORKLOAD"
echo "Engine: $ENGINE"
echo "Iterations: $ITERATIONS"
echo "Timestamp: $TIMESTAMP"

SELECTED_ENGINES=$(select_engines)
SELECTED_WORKLOADS=$(select_workloads)

echo ""
echo "📋 Selected engines: $SELECTED_ENGINES"
echo "📋 Selected workloads: $SELECTED_WORKLOADS"

mock_server_pid=""

trap 'echo "Cleaning up..."; stop_mock_server "$mock_server_pid"; exit 1' INT TERM

for workload_key in $SELECTED_WORKLOADS; do
    workload_config="${WORKLOAD_CONFIGS[$workload_key]}"
    
    echo ""
    echo "============================================================"
    echo "WORKLOAD: $(echo "$workload_config" | jq -r '.name')"
    echo "Description: $(echo "$workload_config" | jq -r '.description')"
    echo "============================================================"
    
    # Extract workload parameters
    local latency_ms=$(echo "$workload_config" | jq -r '.latency_ms')
    local loss_rate=$(echo "$workload_config" | jq -r '.loss_rate')
    local adaptive_throttle=$(echo "$workload_config" | jq -r '.adaptive_throttle // "false"')
    local throttle_chunks=$(echo "$workload_config" | jq -r '.throttle_chunks // ""')
    local throttle_speed=$(echo "$workload_config" | jq -r '.throttle_speed // 10000')
    
    # Start mock server with workload configuration
    mock_server_pid=$(start_mock_server "$latency_ms" "$loss_rate" "$adaptive_throttle" "$throttle_chunks" "$throttle_speed")
    
    # Process files
    for file in $(echo "$workload_config" | jq -r '.files[]'); do
        local url="http://$MOCK_SERVER_ADDR/files/$file"
        local base_name=$(basename "$file" .bin)
        
        for engine_name in $SELECTED_ENGINES; do
            for connections in $(echo "$workload_config" | jq -r '.connections[]'); do
                for ((i=1; i<=$ITERATIONS; i++)); do
                    local output_file="$RESULTS_DIR/${base_name}_${engine_name}_c${connections}_i${i}.bin"
                    
                    run_benchmark "$engine_name" "$url" "$output_file" "$connections" "$i"
                done
            done
        done
    done
    
    # Stop mock server between workloads
    stop_mock_server "$mock_server_pid"
    mock_server_pid=""
    sleep 3
done

echo ""
echo "✅ Benchmark suite completed!"
echo "Results saved to: $RESULTS_FILE"

# Summary
SUCCESSFUL=$(echo "$RESULTS_JSON" | jq '[.[] | select(.success == true)] | length')
FAILED=$(echo "$RESULTS_JSON" | jq '[.[] | select(.success == false)] | length')
TOTAL=$(echo "$RESULTS_JSON" | jq 'length')

echo ""
echo "📊 Summary:"
echo "Total runs: $TOTAL"
echo "Successful: $SUCCESSFUL"
echo "Failed: $FAILED"

if [ $SUCCESSFUL -gt 0 ]; then
    echo ""
    echo "🏆 Top performers:"
    echo "$RESULTS_JSON" | jq -r '[.[] | select(.success == true)] | group_by(.engine) | map({engine: .[0].engine, avg_throughput: (map(.throughput_mbps) | add / length), runs: length}) | sort_by(-.avg_throughput) | .[] | "\(.engine): \(.avg_throughput) MB/s (\(.runs) runs)"'
fi

echo ""
echo "📈 Generate detailed report with: ./collect-metrics.sh"
