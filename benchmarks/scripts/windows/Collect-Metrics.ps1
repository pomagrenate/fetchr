# Collect-Metrics.ps1
# Metrics collection and report generation for Windows benchmarks

param(
    [Parameter(Mandatory=$false)]
    [string]$ResultsFile,
    
    [Parameter(Mandatory=$false)]
    [string]$OutputDir,
    
    [Parameter(Mandatory=$false)]
    [switch]$Detailed
)

$ErrorActionPreference = "Stop"
$ScriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Split-Path -Parent (Split-Path -Parent $ScriptRoot)

# Load configuration
$ConfigPath = "$ScriptRoot\benchmark-config.json"
if (Test-Path $ConfigPath) {
    $Config = Get-Content $ConfigPath | ConvertFrom-Json
} else {
    Write-Warning "Benchmark configuration not found, using defaults"
    $Config = @{
        ResultsDir = "$RepoRoot\benchmarks\results"
        ReportsDir = "$RepoRoot\benchmarks\reports"
    }
}

# Auto-detect latest results file if not specified
if (-not $ResultsFile) {
    $latestResult = Get-ChildItem $Config.ResultsDir -Filter "benchmark-*.json" | 
                    Sort-Object LastWriteTime -Descending | 
                    Select-Object -First 1
    
    if ($latestResult) {
        $ResultsFile = $latestResult.FullName
        Write-Host "Using latest results file: $ResultsFile" -ForegroundColor Green
    } else {
        Write-Error "No results files found in $($Config.ResultsDir)"
        exit 1
    }
}

if (-not (Test-Path $ResultsFile)) {
    Write-Error "Results file not found: $ResultsFile"
    exit 1
}

# Set output directory
if (-not $OutputDir) {
    $OutputDir = $Config.ReportsDir
}

if (-not (Test-Path $OutputDir)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}

Write-Host "📊 Collecting metrics from: $ResultsFile" -ForegroundColor Cyan
Write-Host "Output directory: $OutputDir" -ForegroundColor Cyan

# Load results
$Results = Get-Content $ResultsFile | ConvertFrom-Json

if ($Results.Count -eq 0) {
    Write-Error "No results found in file"
    exit 1
}

Write-Host "Loaded $($Results.Count) benchmark results" -ForegroundColor Green

# Calculate aggregate metrics by engine
$EngineMetrics = $Results | Group-Object Engine | ForEach-Object {
    $engineResults = $_.Group
    $successful = $engineResults | Where-Object { $_.Success }
    $failed = $engineResults | Where-Object { -not $_.Success }
    
    $avgThroughput = if ($successful.Count -gt 0) {
        ($successful | Measure-Object -Property ThroughputMBps -Average).Average
    } else { 0 }
    
    $maxThroughput = if ($successful.Count -gt 0) {
        ($successful | Measure-Object -Property ThroughputMBps -Maximum).Maximum
    } else { 0 }
    
    $minThroughput = if ($successful.Count -gt 0) {
        ($successful | Measure-Object -Property ThroughputMBps -Minimum).Minimum
    } else { 0 }
    
    $avgCpuUsage = if ($successful.Count -gt 0) {
        ($successful | Measure-Object -Property CpuUsagePercent -Average).Average
    } else { 0 }
    
    $avgMemoryMB = if ($successful.Count -gt 0) {
        ($successful | Measure-Object -Property PeakMemoryMB -Average).Average
    } else { 0 }
    
    $avgFragments = if ($successful.Count -gt 0) {
        $withFragments = $successful | Where-Object { $_.Fragments -ne $null }
        if ($withFragments.Count -gt 0) {
            ($withFragments | Measure-Object -Property Fragments -Average).Average
        } else { $null }
    } else { $null }
    
    $avgDuration = if ($successful.Count -gt 0) {
        ($successful | Measure-Object -Property DurationSeconds -Average).Average
    } else { 0 }
    
    # Calculate CPU cost per GB
    $totalGB = ($successful | Measure-Object -Property FileSizeBytes -Sum).Sum / 1GB
    $cpuCostPerGB = if ($totalGB -gt 0) {
        $avgCpuUsage / $totalGB
    } else { 0 }
    
    [PSCustomObject]@{
        Engine = $_.Name
        TotalRuns = $engineResults.Count
        SuccessfulRuns = $successful.Count
        FailedRuns = $failed.Count
        SuccessRate = if ($engineResults.Count -gt 0) { [math]::Round(($successful.Count / $engineResults.Count) * 100, 1) } else { 0 }
        AvgThroughputMBps = [math]::Round($avgThroughput, 2)
        MaxThroughputMBps = [math]::Round($maxThroughput, 2)
        MinThroughputMBps = [math]::Round($minThroughput, 2)
        ThroughputStdDev = if ($successful.Count -gt 1) {
            $mean = $avgThroughput
            $variance = ($successful | ForEach-Object { [math]::Pow($_.ThroughputMBps - $mean, 2) } | Measure-Object -Average).Average
            [math]::Round([math]::Sqrt($variance), 2)
        } else { 0 }
        AvgCpuUsagePercent = [math]::Round($avgCpuUsage, 2)
        AvgMemoryMB = [math]::Round($avgMemoryMB, 2)
        AvgFragments = if ($avgFragments) { [math]::Round($avgFragments, 1) } else { $null }
        AvgDurationSeconds = [math]::Round($avgDuration, 2)
        CpuCostPerGB = [math]::Round($cpuCostPerGB, 3)
    }
}

# Calculate metrics by connection count
$ConnectionMetrics = $Results | Where-Object { $_.Success } | Group-Object Connections | ForEach-Object {
    $connResults = $_.Group
    
    [PSCustomObject]@{
        Connections = $_.Name
        AvgThroughputMBps = [math]::Round(($connResults | Measure-Object -Property ThroughputMBps -Average).Average, 2)
        AvgCpuUsagePercent = [math]::Round(($connResults | Measure-Object -Property CpuUsagePercent -Average).Average, 2)
        AvgMemoryMB = [math]::Round(($connResults | Measure-Object -Property PeakMemoryMB -Average).Average, 2)
        Runs = $connResults.Count
    }
}

# Generate Markdown report
$Timestamp = Get-Date -Format "yyyyMMdd-HHmmss"
$ReportFile = "$OutputDir\benchmark-report-$Timestamp.md"

$Markdown = @"
# Fetchr Benchmark Report

**Generated:** $(Get-Date -Format "yyyy-MM-dd HH:mm:ss")  
**Results File:** $ResultsFile  
**Total Runs:** $($Results.Count)

## Executive Summary

| Engine | Success Rate | Avg Throughput (MB/s) | Avg CPU (%) | Avg Memory (MB) | Avg Fragments | CPU Cost/GB |
|--------|--------------|------------------------|-------------|-----------------|---------------|-------------|
"@

foreach ($metric in $EngineMetrics | Sort-Object AvgThroughputMBps -Descending) {
    $fragments = if ($metric.AvgFragments) { $metric.AvgFragments } else { "N/A" }
    $Markdown += "`n| $($metric.Engine) | $($metric.SuccessRate)% | $($metric.AvgThroughputMBps) | $($metric.AvgCpuUsagePercent) | $($metric.AvgMemoryMB) | $fragments | $($metric.CpuCostPerGB) |"
}

$Markdown += @"

## Detailed Engine Performance

### Throughput Analysis

| Engine | Avg (MB/s) | Max (MB/s) | Min (MB/s) | Std Dev | Runs |
|--------|------------|------------|------------|---------|------|
"@

foreach ($metric in $EngineMetrics | Sort-Object AvgThroughputMBps -Descending) {
    $Markdown += "`n| $($metric.Engine) | $($metric.AvgThroughputMBps) | $($metric.MaxThroughputMBps) | $($metric.MinThroughputMBps) | $($metric.ThroughputStdDev) | $($metric.SuccessfulRuns) |"
}

$Markdown += @"

### Resource Utilization

| Engine | Avg CPU (%) | Avg Memory (MB) | Avg Duration (s) | CPU Cost/GB |
|--------|-------------|-----------------|------------------|-------------|
"@

foreach ($metric in $EngineMetrics | Sort-Object AvgCpuUsagePercent) {
    $Markdown += "`n| $($metric.Engine) | $($metric.AvgCpuUsagePercent) | $($metric.AvgMemoryMB) | $($metric.AvgDurationSeconds) | $($metric.CpuCostPerGB) |"
}

$Markdown += @"

### File System Fragmentation

| Engine | Avg Fragments | Note |
|--------|---------------|------|
"@

foreach ($metric in $EngineMetrics | Sort-Object { if ($_.AvgFragments) { $_.AvgFragments } else { 999 } }) {
    $fragments = if ($metric.AvgFragments) { $metric.AvgFragments } else { "N/A" }
    $note = if ($metric.AvgFragments -eq 1) { "Optimal" } elseif ($metric.AvgFragments -gt 1) { "Fragmented" } else { "Not measured" }
    $Markdown += "`n| $($metric.Engine) | $fragments | $note |"
}

$Markdown += @"

## Concurrency Scaling Analysis

| Connections | Avg Throughput (MB/s) | Avg CPU (%) | Avg Memory (MB) | Runs |
|-------------|------------------------|-------------|-----------------|------|
"@

foreach ($metric in $ConnectionMetrics | Sort-Object Connections) {
    $Markdown += "`n| $($metric.Connections) | $($metric.AvgThroughputMBps) | $($metric.AvgCpuUsagePercent) | $($metric.AvgMemoryMB) | $($metric.Runs) |"
}

$Markdown += @"

## Success Rate Analysis

| Engine | Total Runs | Successful | Failed | Success Rate |
|--------|------------|------------|--------|-------------|
"@

foreach ($metric in $EngineMetrics) {
    $Markdown += "`n| $($metric.Engine) | $($metric.TotalRuns) | $($metric.SuccessfulRuns) | $($metric.FailedRuns) | $($metric.SuccessRate)% |"
}

# Add detailed results if requested
if ($Detailed) {
    $Markdown += @"

## Detailed Results

| Engine | Iteration | Connections | File Size (MB) | Duration (s) | Throughput (MB/s) | CPU (%) | Memory (MB) | Fragments | Status |
|--------|-----------|-------------|----------------|--------------|-------------------|---------|-------------|-----------|--------|
"@
    
    foreach ($result in $Results | Sort-Object Engine, Iteration, Connections) {
        $fileSizeMB = [math]::Round($result.FileSizeBytes / 1MB, 2)
        $status = if ($result.Success) { "✓" } else { "✗" }
        $fragments = if ($result.Fragments) { $result.Fragments } else { "N/A" }
        
        $Markdown += "`n| $($result.Engine) | $($result.Iteration) | $($result.Connections) | $fileSizeMB | $($result.DurationSeconds) | $($result.ThroughputMBps) | $($result.CpuUsagePercent) | $($result.PeakMemoryMB) | $fragments | $status |"
    }
}

$Markdown += @"

## Methodology

### Test Environment
- **Platform:** Windows Native
- **I/O Model:** IOCP (I/O Completion Ports)
- **File System:** NTFS
- **Network:** Loopback with controlled latency/loss

### Metrics Collected
- **Throughput:** Average data transfer rate in MB/s
- **CPU Usage:** Processor time percentage during download
- **Memory:** Peak working set memory in MB
- **Fragmentation:** Physical file fragment count (via contig.exe)
- **CPU Cost/GB:** CPU time required per GB of data transferred

### Test Configuration
- **Iterations:** $($Results | Select-Object -First 1 | ForEach-Object { "See individual results" })
- **Mock Server:** $($Config.MockServerAddress)
- **Network Conditions:** Varied by workload (see workload configs)

## Conclusions

"@

# Add auto-generated conclusions
$topPerformer = $EngineMetrics | Sort-Object AvgThroughputMBps -Descending | Select-Object -First 1
$mostEfficient = $EngineMetrics | Sort-Object CpuCostPerGB | Select-Object -First 1
$leastFragmented = $EngineMetrics | Where-Object { $_.AvgFragments -ne $null } | Sort-Object AvgFragments | Select-Object -First 1

$Markdown += @"

- **Highest Throughput:** $($topPerformer.Engine) ($($topPerformer.AvgThroughputMBps) MB/s)
- **Most CPU Efficient:** $($mostEfficient.Engine) ($($mostEfficient.CpuCostPerGB) CPU/GB)
"@

if ($leastFragmented) {
    $Markdown += "- **Least Fragmented:** $($leastFragmented.Engine) ($($leastFragmented.AvgFragments) fragments)`n"
} else {
    $Markdown += "- **Fragmentation:** Not measured for any engine`n"
}

$Markdown += @"

---
*Generated by Fetchr Benchmark Framework*
*"

# Write report
$Markdown | Out-File -FilePath $ReportFile -Force -Encoding UTF8

Write-Host "✅ Report generated: $ReportFile" -ForegroundColor Green

# Also generate CSV for data analysis
$CsvFile = $ReportFile -replace '\.md$', '.csv'
$EngineMetrics | Export-Csv -Path $CsvFile -NoTypeInformation
Write-Host "✅ CSV export: $CsvFile" -ForegroundColor Green

# Generate JSON summary
$JsonSummary = @{
    GeneratedAt = Get-Date -Format "o"
    ResultsFile = $ResultsFile
    TotalRuns = $Results.Count
    EngineMetrics = $EngineMetrics
    ConnectionMetrics = $ConnectionMetrics
    TopPerformer = $topPerformer.Engine
    MostEfficient = $mostEfficient.Engine
} | ConvertTo-Json -Depth 4

$JsonFile = $ReportFile -replace '\.md$', '-summary.json'
$JsonSummary | Out-File -FilePath $JsonFile -Force -Encoding UTF8
Write-Host "✅ JSON summary: $JsonFile" -ForegroundColor Green

Write-Host "`n📊 Metrics collection complete!" -ForegroundColor Green
Write-Host "View the detailed report: $ReportFile" -ForegroundColor Cyan

# Display summary table
Write-Host "`n📈 Quick Summary:" -ForegroundColor Cyan
$EngineMetrics | Format-Table Engine, SuccessRate, AvgThroughputMBps, AvgCpuUsagePercent, AvgMemoryMB -AutoSize
