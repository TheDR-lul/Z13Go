# Re-enable XInput driver for Legion Go 2 controllers (requires Administrator!)
# Restores normal gamepad functionality in games.
#
# Run: powershell -ExecutionPolicy Bypass -File enable_xinput.ps1

#Requires -RunAsAdministrator

Write-Host "=== Re-enabling XInput for Legion Go 2 Controllers ===" -ForegroundColor Cyan
Write-Host ""

$devices = Get-PnpDevice | Where-Object {
    $_.FriendlyName -eq 'Bluetooth XINPUT-compatible input device' -and
    $_.InstanceId -match '045E.*02E0'
}

if ($devices.Count -eq 0) {
    Write-Host "No 'Bluetooth XINPUT-compatible input device' found." -ForegroundColor Yellow
    exit 1
}

Write-Host "Found $($devices.Count) XInput device(s):" -ForegroundColor Green
foreach ($dev in $devices) {
    Write-Host "  [$($dev.Status)] $($dev.InstanceId)" -ForegroundColor White
}

Write-Host ""
Write-Host "Enabling..." -ForegroundColor Yellow

foreach ($dev in $devices) {
    if ($dev.Status -ne 'OK') {
        Enable-PnpDevice -InstanceId $dev.InstanceId -Confirm:$false
        Write-Host "  ENABLED: $($dev.InstanceId)" -ForegroundColor Green
    } else {
        Write-Host "  Already enabled: $($dev.InstanceId)" -ForegroundColor Gray
    }
}

Write-Host ""
Write-Host "XInput drivers re-enabled. Controllers should appear in XInput again." -ForegroundColor Green
Write-Host "You may need to reconnect the controllers via Bluetooth." -ForegroundColor Yellow
