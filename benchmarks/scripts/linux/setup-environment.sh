#!/bin/bash
# setup-environment.sh
# Environment setup script for Linux Bare-Metal benchmarking

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$(dirname "$(dirname "$SCRIPT_DIR")")" && pwd)"

echo "🔧 Setting up Linux Bare-Metal benchmark environment..."

# 1. Check Linux kernel version
KERNEL_VERSION=$(uname -r)
echo "Kernel version: $KERNEL_VERSION"

KERNEL_MAJOR=$(echo $KERNEL_VERSION | cut -d. -f1)
if [ "$KERNEL_MAJOR" -lt 5 ]; then
    echo "❌ Linux kernel 5.0+ required for io_uring support. Current: $KERNEL_VERSION"
    exit 1
fi

# 2. Check for required tools
echo ""
echo "🔍 Checking required tools..."

REQUIRED_TOOLS=(
    "cargo:Rust toolchain"
    "curl:curl download engine"
)

OPTIONAL_TOOLS=(
    "aria2c:aria2 download engine"
    "axel:Axel download engine"
    "tc:traffic control (netem)"
    "perf:hardware performance counters"
    "filefrag:file fragmentation analysis"
)

check_tool() {
    local tool=$1
    local description=$2
    
    if command -v "$tool" &> /dev/null; then
        echo "✓ $tool found ($description)"
        return 0
    else
        echo "✗ $tool NOT found ($description)"
        return 1
    fi

}

# Check required tools
REQUIRED_MISSING=0
for tool_info in "${REQUIRED_TOOLS[@]}"; do
    tool="${tool_info%%:*}"
    description="${tool_info##*:}"
    
    if ! check_tool "$tool" "$description"; then
        REQUIRED_MISSING=1
    fi
done

if [ $REQUIRED_MISSING -eq 1 ]; then
    echo "❌ Missing required tools. Please install them before continuing."
    exit 1
fi

# Check optional tools
for tool_info in "${OPTIONAL_TOOLS[@]}"; do
    tool="${tool_info%%:*}"
    description="${tool_info##*:}"
    check_tool "$tool" "$description" || true
done

# 3. Create necessary directories
echo ""
echo "📁 Creating directories..."

DIRECTORIES=(
    "$REPO_ROOT/benchmarks/results"
    "$REPO_ROOT/benchmarks/reports"
    "$REPO_ROOT/benchmarks/workloads"
)

for dir in "${DIRECTORIES[@]}"; do
    if [ ! -d "$dir" ]; then
        mkdir -p "$dir"
        echo "✓ Created directory: $dir"
    fi
done

# 4. Build fetchr components
echo ""
echo "🔨 Building fetchr components..."

cd "$REPO_ROOT"

if cargo build --release; then
    echo "✓ fetchr build successful"
else
    echo "❌ Failed to build fetchr"
    exit 1
fi

# 5. Build mock server
echo "🔨 Building mock server..."

if cargo build --release -p fetchr-mock-server; then
    echo "✓ Mock server build successful"
else
    echo "❌ Failed to build mock server"
    exit 1
fi

# 6. Configure traffic control (tc/netem)
echo ""
echo "🌐 Configuring traffic control..."

if command -v tc &> /dev/null; then
    echo "✓ tc found for traffic control"
    
    # Check if loopback interface exists
    if ip link show lo &> /dev/null; then
        echo "✓ Loopback interface available"
        
        # Create tc configuration template
        cat > "$SCRIPT_DIR/tc-config.sh" << 'EOF'
#!/bin/bash
# Traffic control configuration for benchmark testing

ACTION=$1
LATENCY_MS=${2:-50}
LOSS_RATE=${3:-0.2}

case $ACTION in
    apply)
        echo "Applying traffic control: ${LATENCY_MS}ms latency, ${LOSS_RATE}% loss"
        sudo tc qdisc del dev lo root 2>/dev/null || true
        sudo tc qdisc add dev lo root netem delay "${LATENCY_MS}ms" loss "${LOSS_RATE}%"
        echo "✓ Traffic control applied"
        ;;
    remove)
        echo "Removing traffic control"
        sudo tc qdisc del dev lo root 2>/dev/null || true
        echo "✓ Traffic control removed"
        ;;
    show)
        echo "Current traffic control configuration:"
        sudo tc qdisc show dev lo
        ;;
    *)
        echo "Usage: $0 {apply|remove|show} [latency_ms] [loss_rate]"
        echo "Example: $0 apply 50 0.2"
        exit 1
        ;;
esac
EOF
        
        chmod +x "$SCRIPT_DIR/tc-config.sh"
        echo "✓ Created tc configuration template: $SCRIPT_DIR/tc-config.sh"
    else
        echo "⚠ Loopback interface not found"
    fi
else
    echo "⚠ tc not found. Manual traffic control required."
    echo "Install with: sudo apt-get install tc (Debian/Ubuntu) or sudo yum install tc (RHEL/CentOS)"
fi

# 7. Check perf availability
echo ""
echo "📊 Checking performance counters..."

if command -v perf &> /dev/null; then
    echo "✓ perf found for hardware performance counters"
    
    # Test perf access
    if perf stat -e cycles:true echo "test" &> /dev/null; then
        echo "✓ perf access available"
    else
        echo "⚠ perf access restricted. Try: sudo sysctl kernel.perf_event_paranoid=-1"
    fi
else
    echo "⚠ perf not found. Install with: sudo apt-get install linux-tools-common linux-tools-generic"
fi

# 8. Check filefrag availability
if command -v filefrag &> /dev/null; then
    echo "✓ filefrag found for fragmentation analysis"
else
    echo "⚠ filefrag not found. Install with: sudo apt-get install e2fsprogs"
fi

# 9. Create benchmark configuration
echo ""
echo "⚙️ Creating benchmark configuration..."

cat > "$SCRIPT_DIR/benchmark-config.json" << EOF
{
  "MockServerAddress": "127.0.0.1:8080",
  "ResultsDir": "$REPO_ROOT/benchmarks/results",
  "ReportsDir": "$REPO_ROOT/benchmarks/reports",
  "FetchrPath": "$REPO_ROOT/target/release/fetchr",
  "MockServerPath": "$REPO_ROOT/target/release/fetchr-mock-server",
  "WorkloadsDir": "$REPO_ROOT/benchmarks/workloads",
  "TimeoutSeconds": 3600,
  "MaxRetries": 3,
  "UsePerf": $(command -v perf &> /dev/null && echo "true" || echo "false"),
  "UseFilefrag": $(command -v filefrag &> /dev/null && echo "true" || echo "false")
}
EOF

echo "✓ Created benchmark configuration: $SCRIPT_DIR/benchmark-config.json"

# 10. System optimizations
echo ""
echo "⚡ Applying system optimizations..."

# Check and suggest system limits
echo "Current file descriptor limits:"
ulimit -n

if [ $(ulimit -n) -lt 65536 ]; then
    echo "⚠ Consider increasing file descriptor limit: ulimit -n 65536"
fi

# 11. Summary
echo ""
echo "✅ Environment setup complete!"
echo ""
echo "Next steps:"
echo "1. Run: ./run-benchmarks.sh --workload all"
echo "2. View results in: $REPO_ROOT/benchmarks/results"
echo "3. Generate reports with: ./collect-metrics.sh"
echo ""
echo "⚠️  Note: For network simulation, use: sudo ./tc-config.sh apply 50 0.2"
echo "   (50ms latency, 0.2% packet loss)"
