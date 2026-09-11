# Quick manual benchmark test
$ErrorActionPreference = "Stop"

$RepoRoot = "E:\GithubProjects\fetchr"
$ResultsDir = "$RepoRoot\benchmarks\results"
$Timestamp = Get-Date -Format "yyyyMMdd-HHmmss"

# Create results directory
if (-not (Test-Path $ResultsDir)) {
    New-Item -ItemType Directory -Path $ResultsDir -Force | Out-Null
}

Write-Host "🚀 Starting Quick Benchmark Test" -ForegroundColor Cyan
Write-Host "Timestamp: $Timestamp" -ForegroundColor White

# Start mock server
Write-Host "`n🚀 Starting mock server..." -ForegroundColor Cyan
$mockServerProcess = Start-Process -FilePath "$RepoRoot\target\release\fetchr-mock-server.exe" -ArgumentList "--bind 127.0.0.1:8080" -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 3

# Test with PowerShell (as baseline)
Write-Host "`n📊 Testing with PowerShell (baseline)..." -ForegroundColor Cyan
$startTime = Get-Date
Invoke-WebRequest -Uri "http://127.0.0.1:8080/files/10MB.bin" -UseBasicParsing -OutFile "$ResultsDir\powershell_10MB.bin"
$endTime = Get-Date
$duration = ($endTime - $startTime).TotalSeconds
$throughput = [math]::Round((10 / $duration), 2)
Write-Host "✓ PowerShell: $throughput MB/s in $([math]::Round($duration, 2))s" -ForegroundColor Green

# Test with curl
Write-Host "`n📊 Testing with curl..." -ForegroundColor Cyan
$startTime = Get-Date
curl http://127.0.0.1:8080/files/10MB.bin -o "$ResultsDir\curl_10MB.bin"
$endTime = Get-Date
$duration = ($endTime - $startTime).TotalSeconds
$throughput = [math]::Round((10 / $duration), 2)
Write-Host "✓ curl: $throughput MB/s in $([math]::Round($duration, 2))s" -ForegroundColor Green

# Test with fetchr (if it works)
Write-Host "`n📊 Testing with fetchr..." -ForegroundColor Cyan
$startTime = Get-Date
& "$RepoRoot\target\release\fetchr.exe" "http://127.0.0.1:8080/files/10MB.bin" -o "$ResultsDir\fetchr_10MB.bin"
$endTime = Get-Date
$duration = ($endTime - $startTime).TotalSeconds
$throughput = [math]::Round((10 / $duration), 2)
Write-Host "✓ fetchr: $throughput MB/s in $([math]::Round($duration, 2))s" -ForegroundColor Green

# Stop mock server
Write-Host "`n🛑 Stopping mock server..." -ForegroundColor Cyan
if ($mockServerProcess -and !$mockServerProcess.HasExited) {
    $mockServerProcess.Kill()
    $mockServerProcess.WaitForExit()
    Write-Host "✓ Mock server stopped" -ForegroundColor Green
}

# Cleanup test files
Write-Host "`n🧹 Cleaning up test files..." -ForegroundColor Cyan
Remove-Item "$ResultsDir\*.bin" -Force -ErrorAction SilentlyContinue

Write-Host "`n✅ Quick benchmark test complete" -ForegroundColor Green
Write-Host "Framework is working. Mock server is functional" -ForegroundColor Cyan
