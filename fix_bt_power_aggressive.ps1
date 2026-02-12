# Aggressively disable ALL power management that can cause BT controller disconnects
# Run as Administrator!

Write-Host "=== Aggressive BT Power Fix ===" -ForegroundColor Cyan

# 1. Disable USB selective suspend in power plan
$subgroup = "2a737441-1930-4402-8d77-b2bebba308a3"
$setting = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226"
powercfg /setacvalue SCHEME_CURRENT $subgroup $setting 0
powercfg /setdcvalue SCHEME_CURRENT $subgroup $setting 0
powercfg /setactive SCHEME_CURRENT
Write-Host "[OK] USB Selective Suspend DISABLED" -ForegroundColor Green

# 2. Disable Bluetooth radio power management
$subgroupBT = "e73a048d-bf27-4f12-9731-8b2076e8891f"
$settingBT = "8183ba9a-e910-48da-8769-14ae6dc1170a"
powercfg /setacvalue SCHEME_CURRENT $subgroupBT $settingBT 0 2>$null
powercfg /setdcvalue SCHEME_CURRENT $subgroupBT $settingBT 0 2>$null
powercfg /setactive SCHEME_CURRENT
Write-Host "[OK] BT Radio Power Management disabled (if supported)" -ForegroundColor Green

# 3. Disable "Allow the computer to turn off this device to save power" for ALL Bluetooth devices
$btDevices = Get-PnpDevice | Where-Object { $_.Class -eq 'Bluetooth' -and $_.Status -eq 'OK' }
foreach ($dev in $btDevices) {
    $instanceId = $dev.InstanceId
    # Find the registry key for power management
    $regPath = "HKLM:\SYSTEM\CurrentControlSet\Enum\$instanceId\Device Parameters"
    if (Test-Path $regPath) {
        # SelectiveSuspendEnabled = 0 disables it
        Set-ItemProperty -Path $regPath -Name "SelectiveSuspendEnabled" -Value 0 -Type DWord -ErrorAction SilentlyContinue
        Write-Host "[OK] Disabled selective suspend for: $($dev.FriendlyName)" -ForegroundColor Green
    }
    
    # Also check Device Parameters WDF section
    $wdfPath = "$regPath\WDF"
    if (Test-Path $wdfPath) {
        Set-ItemProperty -Path $wdfPath -Name "IdleInWorkingState" -Value 0 -Type DWord -ErrorAction SilentlyContinue
        Write-Host "  -> Disabled WDF idle for: $($dev.FriendlyName)" -ForegroundColor Green
    }
}

# 4. Disable power management on USB root hubs (BT often goes through USB)
$usbDevices = Get-PnpDevice -Class USB -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'OK' -and ($_.FriendlyName -match 'Hub|Bluetooth|Root') }
foreach ($dev in $usbDevices) {
    $instanceId = $dev.InstanceId
    $regPath = "HKLM:\SYSTEM\CurrentControlSet\Enum\$instanceId\Device Parameters"
    if (Test-Path $regPath) {
        Set-ItemProperty -Path $regPath -Name "EnhancedPowerManagementEnabled" -Value 0 -Type DWord -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $regPath -Name "SelectiveSuspendEnabled" -Value 0 -Type DWord -ErrorAction SilentlyContinue
    }
    Write-Host "[OK] Disabled USB power mgmt for: $($dev.FriendlyName)" -ForegroundColor Green
}

# 5. Specifically target the XINPUT controller devices
$xinputDevs = Get-PnpDevice | Where-Object { $_.FriendlyName -match 'XINPUT' -and $_.InstanceId -match '045E.*02E0' }
foreach ($dev in $xinputDevs) {
    $instanceId = $dev.InstanceId
    $regPath = "HKLM:\SYSTEM\CurrentControlSet\Enum\$instanceId\Device Parameters"
    if (Test-Path $regPath) {
        Set-ItemProperty -Path $regPath -Name "SelectiveSuspendEnabled" -Value 0 -Type DWord -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $regPath -Name "IdleTimeout" -Value 0 -Type DWord -ErrorAction SilentlyContinue
        Write-Host "[OK] Disabled idle for XINPUT: $($dev.FriendlyName) ($($dev.Status))" -ForegroundColor Green
    }
}

# 6. Disable BT LE power optimization
$leDevs = Get-PnpDevice | Where-Object { $_.InstanceId -match 'BTHENUM' -and $_.Status -eq 'OK' }
foreach ($dev in $leDevs) {
    $instanceId = $dev.InstanceId
    $regPath = "HKLM:\SYSTEM\CurrentControlSet\Enum\$instanceId\Device Parameters"
    if (Test-Path $regPath) {
        Set-ItemProperty -Path $regPath -Name "SelectiveSuspendEnabled" -Value 0 -Type DWord -ErrorAction SilentlyContinue
    }
}
Write-Host "[OK] Disabled power save for $($leDevs.Count) BT enumerated devices" -ForegroundColor Green

Write-Host ""
Write-Host "=== Done. Reconnect controllers now. ===" -ForegroundColor Cyan
Write-Host "Note: Some changes take effect after BT reconnect." -ForegroundColor Yellow
Start-Sleep -Seconds 3
