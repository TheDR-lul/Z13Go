# Revert all BT power management changes back to Windows defaults
# Run as Administrator!

Write-Host "=== Reverting BT Changes ===" -ForegroundColor Cyan

# 1. Re-enable USB selective suspend in power plan (default = enabled = 1)
$subgroup = "2a737441-1930-4402-8d77-b2bebba308a3"
$setting = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226"
powercfg /setacvalue SCHEME_CURRENT $subgroup $setting 1
powercfg /setdcvalue SCHEME_CURRENT $subgroup $setting 1
powercfg /setactive SCHEME_CURRENT
Write-Host "[OK] USB Selective Suspend re-enabled (default)" -ForegroundColor Green

# 2. Remove HidBth parameters we added
$hidBthPath = "HKLM:\SYSTEM\CurrentControlSet\Services\HidBth\Parameters"
if (Test-Path $hidBthPath) {
    Remove-ItemProperty -Path $hidBthPath -Name "SupervisionTimeout" -ErrorAction SilentlyContinue
    Write-Host "[OK] Removed HidBth SupervisionTimeout" -ForegroundColor Green
}

# 3. Remove BTHUSB parameters
$bthUsbPath = "HKLM:\SYSTEM\CurrentControlSet\Services\BTHUSB\Parameters"
if (Test-Path $bthUsbPath) {
    Remove-ItemProperty -Path $bthUsbPath -Name "SupervisionTimeout" -ErrorAction SilentlyContinue
    Write-Host "[OK] Removed BTHUSB SupervisionTimeout" -ForegroundColor Green
}

# 4. Remove BTHPORT parameters
$bthPortPath = "HKLM:\SYSTEM\CurrentControlSet\Services\BTHPORT\Parameters"
if (Test-Path $bthPortPath) {
    Remove-ItemProperty -Path $bthPortPath -Name "LinkSupervisionTimeout" -ErrorAction SilentlyContinue
    Remove-ItemProperty -Path $bthPortPath -Name "IdleDisconnectTimeout" -ErrorAction SilentlyContinue
    Write-Host "[OK] Removed BTHPORT custom parameters" -ForegroundColor Green
}

# 5. Remove per-device SelectiveSuspendEnabled overrides
$btDevices = Get-PnpDevice -ErrorAction SilentlyContinue | Where-Object { $_.Class -eq 'Bluetooth' -and $_.Status -eq 'OK' }
foreach ($dev in $btDevices) {
    $regPath = "HKLM:\SYSTEM\CurrentControlSet\Enum\$($dev.InstanceId)\Device Parameters"
    if (Test-Path $regPath) {
        Remove-ItemProperty -Path $regPath -Name "SelectiveSuspendEnabled" -ErrorAction SilentlyContinue
        Remove-ItemProperty -Path $regPath -Name "DeviceSelectiveSuspended" -ErrorAction SilentlyContinue
    }
    $wdfPath = "$regPath\WDF"
    if (Test-Path $wdfPath) {
        Remove-ItemProperty -Path $wdfPath -Name "IdleInWorkingState" -ErrorAction SilentlyContinue
    }
}
Write-Host "[OK] Removed per-device BT overrides" -ForegroundColor Green

# 6. Remove USB hub power overrides
$usbDevices = Get-PnpDevice -Class USB -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'OK' -and ($_.FriendlyName -match 'Hub|Bluetooth|Root') }
foreach ($dev in $usbDevices) {
    $regPath = "HKLM:\SYSTEM\CurrentControlSet\Enum\$($dev.InstanceId)\Device Parameters"
    if (Test-Path $regPath) {
        Remove-ItemProperty -Path $regPath -Name "EnhancedPowerManagementEnabled" -ErrorAction SilentlyContinue
        Remove-ItemProperty -Path $regPath -Name "SelectiveSuspendEnabled" -ErrorAction SilentlyContinue
    }
}
Write-Host "[OK] Removed USB hub power overrides" -ForegroundColor Green

# 7. Remove XINPUT device overrides
$xinputDevs = Get-PnpDevice -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -match '045E.*02E0' }
foreach ($dev in $xinputDevs) {
    $regPath = "HKLM:\SYSTEM\CurrentControlSet\Enum\$($dev.InstanceId)\Device Parameters"
    if (Test-Path $regPath) {
        Remove-ItemProperty -Path $regPath -Name "SelectiveSuspendEnabled" -ErrorAction SilentlyContinue
        Remove-ItemProperty -Path $regPath -Name "IdleTimeout" -ErrorAction SilentlyContinue
    }
}
Write-Host "[OK] Removed XINPUT device overrides" -ForegroundColor Green

Write-Host "`n=== All changes reverted to Windows defaults ===" -ForegroundColor Cyan
Start-Sleep -Seconds 2
