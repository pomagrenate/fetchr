# Register Fetchr Native Messaging Host in Windows Registry for Chrome / Edge
$manifestPath = Join-Path $PSScriptRoot "com.fetchr.downloader.json"
$registryPathChrome = "HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.fetchr.downloader"
$registryPathEdge = "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\com.fetchr.downloader"

New-Item -Path $registryPathChrome -Force | Out-Null
Set-ItemProperty -Path $registryPathChrome -Name "(default)" -Value $manifestPath

New-Item -Path $registryPathEdge -Force | Out-Null
Set-ItemProperty -Path $registryPathEdge -Name "(default)" -Value $manifestPath

Write-Host "✅ Fetchr Native Messaging Host registered in Registry!" -ForegroundColor Green
Write-Host "Manifest Path: $manifestPath" -ForegroundColor Cyan
