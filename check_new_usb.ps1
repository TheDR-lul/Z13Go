# Check for any new or errored devices after USB-C connect
Write-Host "=== Devices with errors ===" -ForegroundColor Red
Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Where-Object {
    $_.Status -ne 'OK'
} | Where-Object {
    $_.InstanceId -match 'USB\\VID|045E|17EF|02E0' -or $_.FriendlyName -match 'Legion|Xbox|Controller|Game|Unknown'
} | ForEach-Object {
    Write-Host "  [$($_.Status)] $($_.FriendlyName) | $($_.Class) | $($_.InstanceId)" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "=== ALL non-OK devices ===" -ForegroundColor Red
Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Where-Object {
    $_.Status -eq 'Error' -or $_.Status -eq 'Degraded' -or $_.Status -eq 'Unknown'
} | ForEach-Object {
    Write-Host "  [$($_.Status)] $($_.FriendlyName) | $($_.Class) | $($_.InstanceId)" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "=== Recent USB events (last 5 min) ===" -ForegroundColor Cyan
$after = (Get-Date).AddMinutes(-5)
Get-WinEvent -LogName System -ErrorAction SilentlyContinue | Where-Object {
    $_.TimeCreated -gt $after -and ($_.Message -match 'USB|HID|Bluetooth|controller')
} | Select-Object -First 20 | ForEach-Object {
    Write-Host "  [$($_.TimeCreated.ToString('HH:mm:ss'))] $($_.Message.Substring(0, [Math]::Min(150, $_.Message.Length)))" -ForegroundColor Gray
}

Write-Host ""
Write-Host "=== Check Device Manager install history ===" -ForegroundColor Cyan
Get-WinEvent -LogName "Microsoft-Windows-DeviceSetupManager/Admin" -MaxEvents 20 -ErrorAction SilentlyContinue | ForEach-Object {
    Write-Host "  [$($_.TimeCreated.ToString('HH:mm:ss'))] $($_.Message.Substring(0, [Math]::Min(150, $_.Message.Length)))" -ForegroundColor Gray
}
