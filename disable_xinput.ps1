# Disable XInput driver for Legion Go 2 controllers (requires Administrator!)
# This allows Z13Go to read raw HID data (triggers, paddles, gyro).
# Games will NOT see the controllers until you re-enable with enable_xinput.ps1.
#
# Run: powershell -ExecutionPolicy Bypass -File disable_xinput.ps1

#Requires -RunAsAdministrator

Write-Host "=== Disabling XInput for Legion Go 2 Controllers ===" -ForegroundColor Cyan
Write-Host ""

$devices = Get-PnpDevice | Where-Object {
    $_.FriendlyName -eq 'Bluetooth XINPUT-compatible input device' -and
    $_.InstanceId -match '045E.*02E0'
}

if ($devices.Count -eq 0) {
    Write-Host "No 'Bluetooth XINPUT-compatible input device' found for VID:045E PID:02E0." -ForegroundColor Yellow
    Write-Host "Controllers may not be connected or already disabled." -ForegroundColor Yellow

    # Show what we do see
    Write-Host ""
    Write-Host "All XInput-compatible devices:" -ForegroundColor Gray
    Get-PnpDevice | Where-Object { $_.FriendlyName -match 'XINPUT' } |
        Select-Object Status, FriendlyName, InstanceId | Format-Table -AutoSize
    exit 1
}

Write-Host "Found $($devices.Count) XInput device(s):" -ForegroundColor Green
foreach ($dev in $devices) {
    Write-Host "  [$($dev.Status)] $($dev.InstanceId)" -ForegroundColor White
}

Write-Host ""
Write-Host "Disabling..." -ForegroundColor Yellow

foreach ($dev in $devices) {
    if ($dev.Status -eq 'OK') {
        Disable-PnpDevice -InstanceId $dev.InstanceId -Confirm:$false
        Write-Host "  DISABLED: $($dev.InstanceId)" -ForegroundColor Green
    } else {
        Write-Host "  Already disabled: $($dev.InstanceId)" -ForegroundColor Gray
    }
}

Write-Host ""
Write-Host "XInput drivers disabled. Controllers are now accessible via raw HID." -ForegroundColor Green
Write-Host "Run Z13Go to read raw controller data." -ForegroundColor Cyan
Write-Host "To restore XInput, run: enable_xinput.ps1" -ForegroundColor Yellow
