# Check what devices appear when controller is connected via USB-C
# Run BEFORE and AFTER connecting the controller to see the diff

Write-Host "=== USB Device Scan ===" -ForegroundColor Cyan
Write-Host "Timestamp: $(Get-Date)" -ForegroundColor Gray
Write-Host ""

# All USB devices
Write-Host "--- USB Devices ---" -ForegroundColor Yellow
Get-PnpDevice -Class USB -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'OK' } | ForEach-Object {
    Write-Host "  $($_.FriendlyName) | $($_.InstanceId)" -ForegroundColor White
}

Write-Host ""

# HID devices
Write-Host "--- HID Devices ---" -ForegroundColor Yellow
Get-PnpDevice -Class HIDClass -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'OK' } | ForEach-Object {
    Write-Host "  $($_.FriendlyName) | $($_.InstanceId)" -ForegroundColor White
}

Write-Host ""

# COM ports (serial)
Write-Host "--- COM Ports ---" -ForegroundColor Yellow
Get-PnpDevice -Class Ports -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'OK' } | ForEach-Object {
    Write-Host "  $($_.FriendlyName) | $($_.InstanceId)" -ForegroundColor Green
}

Write-Host ""

# Bluetooth devices
Write-Host "--- Bluetooth Devices ---" -ForegroundColor Yellow
Get-PnpDevice -Class Bluetooth -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'OK' } | ForEach-Object {
    Write-Host "  $($_.FriendlyName) | $($_.InstanceId)" -ForegroundColor White
}

Write-Host ""

# XInput / Game controllers
Write-Host "--- Game Controllers (XInput) ---" -ForegroundColor Yellow
Get-PnpDevice -Class XnaComposite -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'OK' } | ForEach-Object {
    Write-Host "  $($_.FriendlyName) | $($_.InstanceId)" -ForegroundColor White
}
Get-PnpDevice -ErrorAction SilentlyContinue | Where-Object { 
    $_.Status -eq 'OK' -and ($_.FriendlyName -match 'Xbox|XInput|Game|Controller|Gamepad')
} | ForEach-Object {
    Write-Host "  $($_.FriendlyName) [$($_.Class)] | $($_.InstanceId)" -ForegroundColor Green
}

Write-Host ""

# Look for Lenovo / Legion / 045E:02E0 specifically
Write-Host "--- Legion / Microsoft Controller Devices ---" -ForegroundColor Yellow
Get-PnpDevice -ErrorAction SilentlyContinue | Where-Object {
    $_.Status -eq 'OK' -and (
        $_.InstanceId -match '045E.*02E0' -or
        $_.InstanceId -match '17EF' -or
        $_.FriendlyName -match 'Legion|Lenovo.*Controller'
    )
} | ForEach-Object {
    Write-Host "  $($_.FriendlyName) [$($_.Class)] | $($_.InstanceId)" -ForegroundColor Magenta
}

Write-Host ""
Write-Host "=== Done ===" -ForegroundColor Cyan
