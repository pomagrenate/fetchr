# Real-world benchmark script using public servers
$ErrorActionPreference = "Stop"

$RepoRoot = "E:\GithubProjects\fetchr"
$ResultsDir = "$RepoRoot\benchmarks\results"
$Timestamp = Get-Date -Format "yyyyMMdd-HHmmss"

# Create results directory
if (-not (Test-Path $ResultsDir)) {
    New-Item -ItemType Directory -Path $ResultsDir -Force | Out-Null
}

Write-Host "🚀 Real-World Performance Benchmark" -ForegroundColor Cyan
Write-Host "Timestamp: $Timestamp" -ForegroundColor White

# Test URLs (real servers)
$TestFiles = @{
    "1MB" = "https://proof.ovh.net/files/1Mb.dat"
    "10MB" = "https://proof.ovh.net/files/10Mb.dat"
    "100MB" = "https://proof.ovh.net/files/100Mb.dat"
}

$Results = @()

foreach ($FileSize in $TestFiles.Keys) {
    $Url = $TestFiles[$FileSize]
    Write-Host "`n" + ("=" * 60) -ForegroundColor Cyan
    Write-Host "Testing $FileSize file" -ForegroundColor Cyan
    Write-Host "URL: $Url" -ForegroundColor Gray
    Write-Host ("=" * 60) -ForegroundColor Cyan
    
    # Test fetchr
    Write-Host "`n📊 Testing fetchr..." -ForegroundColor Cyan
    $fetchrOutput = "$ResultsDir\fetchr_${FileSize}.bin"
    $startTime = Get-Date
    try {
        & "$RepoRoot\target\release\fetchr.exe" $Url -o $fetchrOutput
        $endTime = Get-Date
        $duration = ($endTime - $startTime).TotalSeconds
        $throughput = [math]::Round(([int]$FileSize.Replace("MB","") / $duration), 2)
        Write-Host "✓ fetchr: $throughput MB/s in $([math]::Round($duration, 2))s" -ForegroundColor Green
        
        $Results += [PSCustomObject]@{
            Engine = "fetchr"
            FileSize = $FileSize
            ThroughputMBps = $throughput
            DurationSeconds = [math]::Round($duration, 2)
            Status = "Success"
        }
    } catch {
        Write-Host "✗ fetchr failed" -ForegroundColor Red
        $Results += [PSCustomObject]@{
            Engine = "fetchr"
            FileSize = $FileSize
            ThroughputMBps = 0
            DurationSeconds = 0
            Status = "Failed"
        }
    }
    
    # Test PowerShell (as baseline)
    Write-Host "`n📊 Testing PowerShell..." -ForegroundColor Cyan
    $psOutput = "$ResultsDir\powershell_${FileSize}.bin"
    $startTime = Get-Date
    try {
        Invoke-WebRequest -Uri $Url -UseBasicParsing -OutFile $psOutput
        $endTime = Get-Date
        $duration = ($endTime - $startTime).TotalSeconds
        $throughput = [math]::Round(([int]$FileSize.Replace("MB","") / $duration), 2)
        Write-Host "✓ PowerShell: $throughput MB/s in $([math]::Round($duration, 2))s" -ForegroundColor Green
        
        $Results += [PSCustomObject]@{
            Engine = "PowerShell"
            FileSize = $FileSize
            ThroughputMBps = $throughput
            DurationSeconds = [math]::Round($duration, 2)
            Status = "Success"
        }
    } catch {
        Write-Host "✗ PowerShell failed" -ForegroundColor Red
        $Results += [PSCustomObject]@{
            Engine = "PowerShell"
            FileSize = $FileSize
            ThroughputMBps = 0
            DurationSeconds = 0
            Status = "Failed"
        }
    }
    
    # Test aria2 if available
    if (Get-Command aria2c -ErrorAction SilentlyContinue) {
        Write-Host "`n📊 Testing aria2..." -ForegroundColor Cyan
        $aria2Output = "$ResultsDir\aria2_${FileSize}.bin"
        $startTime = Get-Date
        try {
            aria2c -x 8 -s 8 -d "$ResultsDir" -o "${FileSize}.aria2.bin" $Url
            $endTime = Get-Date
            $duration = ($endTime - $startTime).TotalSeconds
            $throughput = [math]::Round(([int]$FileSize.Replace("MB","") / $duration), 2)
            Write-Host "✓ aria2: $throughput MB/s in $([math]::Round($duration, 2))s" -ForegroundColor Green
            
            $Results += [PSCustomObject]@{
                Engine = "aria2"
                FileSize = $FileSize
                ThroughputMBps = $throughput
                DurationSeconds = [math]::Round($duration, 2)
                Status = "Success"
            }
        } catch {
            Write-Host "✗ aria2 failed" -ForegroundColor Red
            $Results += [PSCustomObject]@{
                Engine = "aria2"
                FileSize = $FileSize
                ThroughputMBps = 0
                DurationSeconds = 0
                Status = "Failed"
            }
        }
    }
    
    # Cleanup test files
    Start-Sleep -Seconds 2
    Remove-Item "$ResultsDir\*.bin" -Force -ErrorAction SilentlyContinue
}

# Summary
Write-Host "`n" + ("=" * 60) -ForegroundColor Cyan
Write-Host "📊 Benchmark Summary" -ForegroundColor Cyan
Write-Host ("=" * 60) -ForegroundColor Cyan

$Results | Format-Table -AutoSize

# Save results
$Results | Export-Csv -Path "$ResultsDir\benchmark-$Timestamp.csv" -NoTypeInformation
Write-Host "`n✅ Results saved to: $ResultsDir\benchmark-$Timestamp.csv" -ForegroundColor Green

# Cleanup
Remove-Item "test_real_*.dat" -Force -ErrorAction SilentlyContinue
