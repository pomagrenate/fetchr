# Run-Benchmarks.ps1
# Main benchmark execution script for Windows Native environment

param(
    [Parameter(Mandatory=$false)]
    [ValidateSet("all", "lfn", "disk", "tail", "small", "baseline")]
    [string]$Workload = "all",
    
    [Parameter(Mandatory=$false)]
    [ValidateSet("fetchr", "aria2", "curl", "axel", "all")]
    [string]$Engine = "all",
    
    [Parameter(Mandatory=$false)]
    [int]$Iterations = 3,
    
    [Parameter(Mandatory=$false)]
    [switch]$NoCleanup,
    
    [Parameter(Mandatory=$false)]
    [switch]$Verbose
)

$ErrorActionPreference = "Stop"
$ScriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Split-Path -Parent (Split-Path -Parent $ScriptRoot)

# Load configuration
$ConfigPath = "$ScriptRoot\benchmark-config.json"
if (-not (Test-Path $ConfigPath)) {
    Write-Error "Benchmark configuration not found. Run Setup-Environment.ps1 first."
    exit 1
}

$Config = Get-Content $ConfigPath | ConvertFrom-Json

if ($Verbose) {
    Write-Host "📋 Benchmark Configuration:" -ForegroundColor Cyan
    $Config | ConvertTo-Json -Depth 3 | Write-Host
}

# Results tracking
$Results = @()
$Timestamp = Get-Date -Format "yyyyMMdd-HHmmss"
$ResultsFile = "$($Config.ResultsDir)\benchmark-$Timestamp.json"

# Engine configurations
$Engines = @{
    fetchr = @{
        Name = "fetchr"
        Path = $Config.FetchrPath
        Command = { param($url, $output, $connections) 
            & $Config.FetchrPath $url -o $output -c $connections --no-adaptive --no-resume 2>&1
        }
        SupportsConnections = $true
    }
    aria2 = @{
        Name = "aria2"
        Path = "aria2c"
        Command = { param($url, $output, $connections)
            $tempOutput = "$output.aria2"
            & aria2c -x $connections -s $connections -d (Split-Path $output) -o (Split-Path $output -Leaf) $url 2>&1
            if (Test-Path $tempOutput) { Move-Item $tempOutput $output -Force }
        }
        SupportsConnections = $true
    }
    curl = @{
        Name = "curl"
        Path = "curl"
        Command = { param($url, $output, $connections)
            & curl -L -o $output $url 2>&1
        }
        SupportsConnections = $false
    }
    axel = @{
        Name = "axel"
        Path = "axel"
        Command = { param($url, $output, $connections)
            & axel -n $connections -o $output $url 2>&1
        }
        SupportsConnections = $true
    }
}

# Workload definitions
$Workloads = @{
    lfn = @{
        Name = "High-Bandwidth High-Latency Saturation"
        Files = @("100MB.bin", "1GB.bin")
        LatencyMs = 50
        LossRate = 0.002
        Connections = @(4, 8, 16, 32)
        Description = "Long Fat Network simulation with TCP window saturation"
    }
    disk = @{
        Name = "Extreme Disk Pre-allocation"
        Files = @("5GB.bin")
        LatencyMs = 0
        LossRate = 0.0
        Connections = @(8, 16)
        Description = "Non-sequential chunk assembly and fragmentation analysis"
    }
    tail = @{
        Name = "Slow Connection Stalling"
        Files = @("100MB.bin")
        LatencyMs = 0
        LossRate = 0.0
        Connections = @(8)
        AdaptiveThrottle = $true
        ThrottleChunks = "0"
        ThrottleSpeed = 10000
        Description = "Dynamic re-segmentation under degraded conditions"
    }
    small = @{
        Name = "Batch Small-File Ingestion"
        Files = @("small_*.bin")
        LatencyMs = 10
        LossRate = 0.001
        Connections = @(16, 32)
        Description = "HTTP connection pooling and multiplexing efficiency"
    }
    baseline = @{
        Name = "Baseline Performance"
        Files = @("10MB.bin", "100MB.bin")
        LatencyMs = 0
        LossRate = 0.0
        Connections = @(4)
        Description = "Baseline performance without network degradation"
    }
}

function Start-MockServer {
    param(
        [int]$LatencyMs = 0,
        [double]$LossRate = 0.0,
        [bool]$AdaptiveThrottle = $false,
        [string]$ThrottleChunks = "",
        [int]$ThrottleSpeed = 10000
    )
    
    Write-Host "🚀 Starting mock server..." -ForegroundColor Cyan
    
    $args = @(
        "--bind", $Config.MockServerAddress
        "--latency-ms", $LatencyMs
        "--loss-rate", $LossRate
    )
    
    if ($AdaptiveThrottle) {
        $args += "--adaptive-throttle"
        $args += "--throttle-chunks", $ThrottleChunks
        $args += "--throttle-speed", $ThrottleSpeed
    }
    
    $process = Start-Process -FilePath $Config.MockServerPath -ArgumentList $args -PassThru -WindowStyle Hidden
    
    # Wait for server to be ready
    Start-Sleep -Seconds 2
    
    # Check if server is responsive
    try {
        $response = Invoke-WebRequest -Uri "http://$($Config.MockServerAddress)/health" -UseBasicParsing -TimeoutSec 5
        if ($response.StatusCode -eq 200) {
            Write-Host "✓ Mock server ready at http://$($Config.MockServerAddress)" -ForegroundColor Green
            return $process
        } else {
            throw "Server not ready"
        }
    } catch {
        Write-Error "Failed to start mock server: $_"
        if ($process) { $process.Kill() }
        exit 1
    }
}

function Stop-MockServer {
    param($Process)
    
    if ($Process -and !$Process.HasExited) {
        Write-Host "🛑 Stopping mock server..." -ForegroundColor Cyan
        $Process.Kill()
        $Process.WaitForExit()
        Write-Host "✓ Mock server stopped" -ForegroundColor Green
    }
}

function Get-SystemMetrics {
    $process = Get-Process -Id $PID
    
    $metrics = @{
        Timestamp = Get-Date -Format "o"
        ProcessId = $PID
        WorkingSetMB = [math]::Round($process.WorkingSet64 / 1MB, 2)
        PrivateMemoryMB = [math]::Round($process.PrivateMemorySize64 / 1MB, 2)
        CpuTime = $process.TotalProcessorTime.TotalSeconds
    }
    
    # Get system-wide metrics
    try {
        $cpuCounter = Get-Counter "\Processor(_Total)\% Processor Time" -SampleInterval 1 -MaxSamples 1 -ErrorAction SilentlyContinue
        if ($cpuCounter) {
            $metrics.CpuUsage = [math]::Round($cpuCounter.CounterSamples[0].CookedValue, 2)
        }
    } catch {
        $metrics.CpuUsage = $null
    }
    
    return $metrics
}

function Measure-FileFragmentation {
    param([string]$FilePath)
    
    if (Get-Command contig -ErrorAction SilentlyContinue) {
        try {
            $output = contig -v $FilePath 2>&1
            if ($output -match "fragments:\s+(\d+)") {
                return [int]$matches[1]
            }
        } catch {
            Write-Warning "Failed to analyze fragmentation: $_"
        }
    }
    
    return $null
}

function Invoke-Benchmark {
    param(
        [string]$EngineName,
        [string]$Url,
        [string]$OutputFile,
        [int]$Connections = 4,
        [int]$Iteration = 1
    )
    
    Write-Host "`n📊 Running $EngineName (iteration $Iteration, connections: $Connections)..." -ForegroundColor Cyan
    
    $engine = $Engines[$EngineName]
    if (-not $engine) {
        Write-Error "Unknown engine: $EngineName"
        return $null
    }
    
    # Check if engine is available
    if ($EngineName -ne "fetchr" -and -not (Get-Command $engine.Path -ErrorAction SilentlyContinue)) {
        Write-Warning "Engine $EngineName not available, skipping"
        return $null
    }
    
    # Clean up existing file
    if (Test-Path $OutputFile) {
        Remove-Item $OutputFile -Force
    }
    
    # Collect initial metrics
    $initialMetrics = Get-SystemMetrics
    $startTime = Get-Date
    
    # Run the download
    $output = $null
    $exitCode = 0
    
    try {
        if ($engine.SupportsConnections) {
            $output = & $engine.Command $Url $OutputFile $Connections
        } else {
            $output = & $engine.Command $Url $OutputFile
        }
        $exitCode = $LASTEXITCODE
    } catch {
        $exitCode = 1
        $output = $_.Exception.Message
    }
    
    $endTime = Get-Date
    $duration = ($endTime - $startTime).TotalSeconds
    
    # Collect final metrics
    $finalMetrics = Get-SystemMetrics
    
    # Verify file
    $fileSize = 0
    $fileExists = $false
    if (Test-Path $OutputFile) {
        $fileExists = $true
        $fileSize = (Get-Item $OutputFile).Length
    }
    
    # Calculate metrics
    $throughputMBps = if ($duration -gt 0 -and $fileSize -gt 0) {
        [math]::Round(($fileSize / 1MB) / $duration, 2)
    } else { 0 }
    
    $cpuUsage = if ($finalMetrics.CpuTime -gt $initialMetrics.CpuTime -and $duration -gt 0) {
        [math]::Round((($finalMetrics.CpuTime - $initialMetrics.CpuTime) / $duration) * 100, 2)
    } else { 0 }
    
    $memoryDeltaMB = $finalMetrics.WorkingSetMB - $initialMetrics.WorkingSetMB
    
    # Analyze fragmentation
    $fragments = if ($fileExists) { Measure-FileFragmentation -FilePath $OutputFile } else { $null }
    
    $result = @{
        Engine = $EngineName
        Iteration = $Iteration
        Connections = $Connections
        Url = $Url
        OutputFile = $OutputFile
        FileExists = $fileExists
        FileSizeBytes = $fileSize
        DurationSeconds = [math]::Round($duration, 3)
        ThroughputMBps = $throughputMBps
        ExitCode = $exitCode
        Success = ($exitCode -eq 0 -and $fileExists)
        CpuUsagePercent = $cpuUsage
        MemoryDeltaMB = $memoryDeltaMB
        PeakMemoryMB = $finalMetrics.WorkingSetMB
        Fragments = $fragments
        Timestamp = Get-Date -Format "o"
        Output = if ($Verbose) { $output } else { $null }
    }
    
    if ($result.Success) {
        Write-Host "✓ Success: $throughputMBps MB/s in $([math]::Round($duration, 2))s" -ForegroundColor Green
    } else {
        Write-Host "✗ Failed: Exit code $exitCode" -ForegroundColor Red
        if ($Verbose) { Write-Host $output -ForegroundColor Gray }
    }
    
    return $result
}

function Select-Engines {
    if ($Engine -eq "all") {
        return $Engines.Keys
    } else {
        return @($Engine)
    }
}

function Select-Workloads {
    if ($Workload -eq "all") {
        return $Workloads.Keys
    } else {
        return @($Workload)
    }
}

# Main execution
Write-Host "🚀 Starting fetchr benchmark suite" -ForegroundColor Cyan
Write-Host "Workload: $Workload" -ForegroundColor White
Write-Host "Engine: $Engine" -ForegroundColor White
Write-Host "Iterations: $Iterations" -ForegroundColor White
Write-Host "Timestamp: $Timestamp" -ForegroundColor White

$selectedEngines = Select-Engines
$selectedWorkloads = Select-Workloads

Write-Host "`n📋 Selected engines: $($selectedEngines -join ', ')" -ForegroundColor Cyan
Write-Host "📋 Selected workloads: $($selectedWorkloads -join ', ')" -ForegroundColor Cyan

$mockServerProcess = $null

try {
    foreach ($workloadKey in $selectedWorkloads) {
        $workload = $Workloads[$workloadKey]
        
        Write-Host "`n" + ("=" * 60) -ForegroundColor Cyan
        Write-Host "WORKLOAD: $($workload.Name)" -ForegroundColor Cyan
        Write-Host "Description: $($workload.Description)" -ForegroundColor Gray
        Write-Host ("=" * 60) -ForegroundColor Cyan
        
        # Start mock server with workload configuration
        $mockServerProcess = Start-MockServer `
            -LatencyMs $workload.LatencyMs `
            -LossRate $workload.LossRate `
            -AdaptiveThrottle $workload.AdaptiveThrottle `
            -ThrottleChunks $workload.ThrottleChunks `
            -ThrottleSpeed $workload.ThrottleSpeed
        
        foreach ($file in $workload.Files) {
            $url = "http://$($Config.MockServerAddress)/files/$file"
            $baseName = [System.IO.Path]::GetFileNameWithoutExtension($file)
            
            foreach ($engineName in $selectedEngines) {
                foreach ($connections in $workload.Connections) {
                    for ($i = 1; $i -le $Iterations; $i++) {
                        $outputFile = "$($Config.ResultsDir)\${baseName}_${engineName}_c${connections}_i${i}.bin"
                        
                        $result = Invoke-Benchmark `
                            -EngineName $engineName `
                            -Url $url `
                            -OutputFile $outputFile `
                            -Connections $connections `
                            -Iteration $i
                        
                        if ($result) {
                            $Results += $result
                            
                            # Save intermediate results
                            $Results | ConvertTo-Json -Depth 4 | Out-File $ResultsFile -Force
                        }
                        
                        # Cleanup between iterations
                        if (-not $NoCleanup -and (Test-Path $outputFile)) {
                            Remove-Item $outputFile -Force
                        }
                        
                        # Small delay between iterations
                        Start-Sleep -Seconds 2
                    }
                }
            }
        }
        
        # Stop mock server between workloads
        Stop-MockServer -Process $mockServerProcess
        $mockServerProcess = $null
        Start-Sleep -Seconds 3
    }
    
    Write-Host "`n✅ Benchmark suite completed!" -ForegroundColor Green
    Write-Host "Results saved to: $ResultsFile" -ForegroundColor White
    
    # Summary
    $successful = $Results | Where-Object { $_.Success }
    $failed = $Results | Where-Object { -not $_.Success }
    
    Write-Host "`n📊 Summary:" -ForegroundColor Cyan
    Write-Host "Total runs: $($Results.Count)" -ForegroundColor White
    Write-Host "Successful: $($successful.Count)" -ForegroundColor Green
    Write-Host "Failed: $($failed.Count)" -ForegroundColor Red
    
    if ($successful.Count -gt 0) {
        Write-Host "`n🏆 Top performers:" -ForegroundColor Cyan
        $topPerformers = $successful | Group-Object Engine | ForEach-Object {
            $avgThroughput = ($_.Group | Measure-Object -Property ThroughputMBps -Average).Average
            [PSCustomObject]@{
                Engine = $_.Name
                AvgThroughputMBps = [math]::Round($avgThroughput, 2)
                Runs = $_.Count
            }
        } | Sort-Object AvgThroughputMBps -Descending
        
        $topPerformers | Format-Table -AutoSize
    }
    
} catch {
    Write-Error "Benchmark suite failed: $_"
    exit 1
} finally {
    # Cleanup
    if ($mockServerProcess) {
        Stop-MockServer -Process $mockServerProcess
    }
}

Write-Host "`n📈 Generate detailed report with: .\Collect-Metrics.ps1" -ForegroundColor Cyan
