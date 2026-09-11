# Setup-Environment.ps1
# Environment setup script for Windows Native benchmarking

param(
    [switch]$Force
)

$ErrorActionPreference = "Stop"
$ScriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Split-Path -Parent (Split-Path -Parent $ScriptRoot)

Write-Host "🔧 Setting up Windows Native benchmark environment..." -ForegroundColor Cyan

# 1. Check PowerShell version
$PSVersion = $PSVersionTable.PSVersion
Write-Host "PowerShell version: $PSVersion" -ForegroundColor Green

if ($PSVersion.Major -lt 5) {
    Write-Error "PowerShell 5.1+ required. Current version: $PSVersion"
    exit 1
}

# 2. Check Windows version
$WindowsVersion = [System.Environment]::OSVersion.Version
Write-Host "Windows version: $WindowsVersion" -ForegroundColor Green

# 3. Create necessary directories
$Directories = @(
    "$RepoRoot\benchmarks\results",
    "$RepoRoot\benchmarks\reports",
    "$RepoRoot\benchmarks\workloads"
)

foreach ($Dir in $Directories) {
    if (-not (Test-Path $Dir)) {
        New-Item -ItemType Directory -Path $Dir -Force | Out-Null
        Write-Host "Created directory: $Dir" -ForegroundColor Green
    }
}

# 4. Check for required tools
Write-Host "`n🔍 Checking required tools..." -ForegroundColor Cyan

$RequiredTools = @{
    "cargo" = "Rust toolchain"
    "curl" = "curl download engine"
}

$OptionalTools = @{
    "aria2c" = "aria2 download engine"
    "axel" = "Axel download engine"
    "clumsy" = "Network traffic control"
    "contig" = "File fragmentation analysis"
}

foreach ($Tool in $RequiredTools.Keys) {
    if (Get-Command $Tool -ErrorAction SilentlyContinue) {
        Write-Host "✓ $Tool found" -ForegroundColor Green
    } else {
        Write-Host "✗ $Tool NOT found (required: $($RequiredTools[$Tool]))" -ForegroundColor Red
        exit 1
    }
}

foreach ($Tool in $OptionalTools.Keys) {
    if (Get-Command $Tool -ErrorAction SilentlyContinue) {
        Write-Host "✓ $Tool found" -ForegroundColor Green
    } else {
        Write-Host "⚠ $Tool NOT found (optional: $($OptionalTools[$Tool]))" -ForegroundColor Yellow
    }
}

# 5. Build fetchr components
Write-Host "`n🔨 Building fetchr components..." -ForegroundColor Cyan

Set-Location $RepoRoot

try {
    cargo build --release 2>&1 | Out-Null
    Write-Host "✓ fetchr build successful" -ForegroundColor Green
} catch {
    Write-Error "Failed to build fetchr: $_"
    exit 1
}

# 6. Build mock server
Write-Host "🔨 Building mock server..." -ForegroundColor Cyan

try {
    cargo build --release -p fetchr-mock-server 2>&1 | Out-Null
    Write-Host "✓ Mock server build successful" -ForegroundColor Green
} catch {
    Write-Error "Failed to build mock server: $_"
    exit 1
}

# 7. Configure Windows performance counters
Write-Host "`n📊 Configuring performance counters..." -ForegroundColor Cyan

try {
    $ProcessorCounter = Get-Counter -Counter "\Processor(_Total)\% Processor Time" -SampleInterval 1 -MaxSamples 1 -ErrorAction SilentlyContinue
    if ($ProcessorCounter) {
        Write-Host "✓ Processor performance counter available" -ForegroundColor Green
    } else {
        Write-Host "⚠ Processor performance counter not available" -ForegroundColor Yellow
    }

    $ProcessCounter = Get-Counter -Counter "\Process(_Total)\Working Set" -SampleInterval 1 -MaxSamples 1 -ErrorAction SilentlyContinue
    if ($ProcessCounter) {
        Write-Host "✓ Process performance counter available" -ForegroundColor Green
    } else {
        Write-Host "⚠ Process performance counter not available" -ForegroundColor Yellow
    }
} catch {
    Write-Host "⚠ Could not verify performance counters: $_" -ForegroundColor Yellow
}

# 8. Set up network traffic control (Clumsy)
Write-Host "`n🌐 Setting up network traffic control..." -ForegroundColor Cyan

if (Get-Command clumsy -ErrorAction SilentlyContinue) {
    Write-Host "✓ Clumsy found for traffic control" -ForegroundColor Green
    
    $ClumsyConfig = @"
# Clumsy configuration for benchmark testing
# Filter: outbound and ip.DstAddr == 127.0.0.1
# Lag: 50ms (adjust based on workload)
# Drop: 0.2% (adjust based on workload)
"@
    
    $ClumsyConfigPath = "$ScriptRoot\clumsy-config.txt"
    $ClumsyConfig | Out-File -FilePath $ClumsyConfigPath -Force
    Write-Host "Created clumsy configuration template: $ClumsyConfigPath" -ForegroundColor Green
} else {
    Write-Host "⚠ Clumsy not found. Manual traffic control required." -ForegroundColor Yellow
    Write-Host "Install from: http://jagt.github.io/clumsy/" -ForegroundColor Gray
}

# 9. Create benchmark configuration
Write-Host "`n⚙️ Creating benchmark configuration..." -ForegroundColor Cyan

$BenchmarkConfig = @{
    MockServerAddress = "127.0.0.1:8080"
    ResultsDir = "$RepoRoot\benchmarks\results"
    ReportsDir = "$RepoRoot\benchmarks\reports"
    FetchrPath = "$RepoRoot\target\release\fetchr.exe"
    MockServerPath = "$RepoRoot\target\release\fetchr-mock-server.exe"
    WorkloadsDir = "$RepoRoot\benchmarks\workloads"
    TimeoutSeconds = 3600
    MaxRetries = 3
}

$ConfigPath = "$ScriptRoot\benchmark-config.json"
$BenchmarkConfig | ConvertTo-Json -Depth 3 | Out-File -FilePath $ConfigPath -Force
Write-Host "Created benchmark configuration: $ConfigPath" -ForegroundColor Green

# 10. Summary
Write-Host "`n✅ Environment setup complete!" -ForegroundColor Green
Write-Host "`nNext steps:" -ForegroundColor Cyan
Write-Host "1. Run: .\Run-Benchmarks.ps1 -Workload all" -ForegroundColor White
Write-Host "2. View results in: $RepoRoot\benchmarks\results" -ForegroundColor White
Write-Host "3. Generate reports with: .\Collect-Metrics.ps1" -ForegroundColor White

Write-Host "`n⚠️ Note: For accurate network simulation, run Clumsy with appropriate configuration before benchmarking." -ForegroundColor Yellow
