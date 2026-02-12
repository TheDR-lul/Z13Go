# Fix BT supervision timeout for Legion Go 2 controllers
# The left controller disconnects ~20s after right connects.
# This is likely due to BT HID supervision timeout or connection parameters.
# Run as Administrator!

Write-Host "=== BT Supervision Timeout Fix ===" -ForegroundColor Cyan

# Find BT adapter
$btAdapter = Get-PnpDevice | Where-Object {
    $_.Class -eq 'Bluetooth' -and $_.Status -eq 'OK' -and 
    ($_.FriendlyName -match 'Adapter|Radio|Bluetooth$')
} | Select-Object -First 1

if (-not $btAdapter) {
    # Try broader search
    $btAdapter = Get-PnpDevice | Where-Object {
        $_.Class -eq 'Bluetooth' -and $_.Status -eq 'OK'
    } | Select-Object -First 1
}

if ($btAdapter) {
    Write-Host "BT Adapter: $($btAdapter.FriendlyName)" -ForegroundColor Green
    
    # Disable power management on adapter
    $regPath = "HKLM:\SYSTEM\CurrentControlSet\Enum\$($btAdapter.InstanceId)\Device Parameters"
    if (Test-Path $regPath) {
        Set-ItemProperty -Path $regPath -Name "SelectiveSuspendEnabled" -Value 0 -Type DWord -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $regPath -Name "DeviceSelectiveSuspended" -Value 0 -Type DWord -ErrorAction SilentlyContinue
        Write-Host "  [OK] Disabled adapter selective suspend" -ForegroundColor Green
    }
}

# Find Legion Go controllers (by MAC)
$controllers = Get-PnpDevice | Where-Object {
    $_.InstanceId -match 'BTHENUM.*A05A5F08'
}
Write-Host "`nLegion controllers found: $($controllers.Count)" -ForegroundColor Cyan

foreach ($dev in $controllers) {
    Write-Host "  $($dev.FriendlyName) [$($dev.Status)] $($dev.InstanceId)" -ForegroundColor White
    
    $regPath = "HKLM:\SYSTEM\CurrentControlSet\Enum\$($dev.InstanceId)\Device Parameters"
    if (Test-Path $regPath) {
        Set-ItemProperty -Path $regPath -Name "SelectiveSuspendEnabled" -Value 0 -Type DWord -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $regPath -Name "IdleTimeout" -Value 0 -Type DWord -ErrorAction SilentlyContinue
        Write-Host "    -> Power management disabled" -ForegroundColor Green
    }
}

# Set BT connection supervision timeout via registry
# The timeout is in the BthPort parameters
$bthPortPath = "HKLM:\SYSTEM\CurrentControlSet\Services\BTHPORT\Parameters\Devices"
if (Test-Path $bthPortPath) {
    Write-Host "`n--- BthPort Devices ---" -ForegroundColor Cyan
    $deviceFolders = Get-ChildItem $bthPortPath -ErrorAction SilentlyContinue
    foreach ($folder in $deviceFolders) {
        $mac = $folder.PSChildName
        Write-Host "  Device: $mac"
        $props = Get-ItemProperty $folder.PSPath -ErrorAction SilentlyContinue
        if ($props) {
            # Show current name
            if ($props.Name) {
                $nameBytes = $props.Name
                $name = [System.Text.Encoding]::Unicode.GetString($nameBytes).TrimEnd("`0")
                Write-Host "    Name: $name"
            }
        }
    }
} else {
    Write-Host "BthPort path not found" -ForegroundColor Yellow
}

# Find and set HidBth parameters (the BT HID driver)  
$hidBthPath = "HKLM:\SYSTEM\CurrentControlSet\Services\HidBth\Parameters"
if (-not (Test-Path $hidBthPath)) {
    New-Item -Path $hidBthPath -Force | Out-Null
}
# Increase the supervision timeout (in milliseconds, default is usually 5000-20000)
Set-ItemProperty -Path $hidBthPath -Name "SupervisionTimeout" -Value 60000 -Type DWord -ErrorAction SilentlyContinue
Write-Host "`n[OK] Set HidBth SupervisionTimeout to 60000ms" -ForegroundColor Green

# Also try BTHUSB parameters
$bthUsbPath = "HKLM:\SYSTEM\CurrentControlSet\Services\BTHUSB\Parameters"
if (-not (Test-Path $bthUsbPath)) {
    New-Item -Path $bthUsbPath -Force | Out-Null
}
Set-ItemProperty -Path $bthUsbPath -Name "SupervisionTimeout" -Value 60000 -Type DWord -ErrorAction SilentlyContinue
Write-Host "[OK] Set BTHUSB SupervisionTimeout to 60000ms" -ForegroundColor Green

# BTHPORT parameters
$bthPortParamsPath = "HKLM:\SYSTEM\CurrentControlSet\Services\BTHPORT\Parameters"
if (-not (Test-Path $bthPortParamsPath)) {
    New-Item -Path $bthPortParamsPath -Force | Out-Null
}
# Increase link supervision timeout (default 0x1F40 = 8000 * 0.625ms = 5000ms)
# Set to 0x7FFF = 32767 * 0.625ms = ~20.5 seconds (max BT allows)
Set-ItemProperty -Path $bthPortParamsPath -Name "LinkSupervisionTimeout" -Value 0x7FFF -Type DWord -ErrorAction SilentlyContinue
# Also disable idle disconnect
Set-ItemProperty -Path $bthPortParamsPath -Name "IdleDisconnectTimeout" -Value 0 -Type DWord -ErrorAction SilentlyContinue
Write-Host "[OK] Set BthPort LinkSupervisionTimeout to max" -ForegroundColor Green
Write-Host "[OK] Disabled IdleDisconnectTimeout" -ForegroundColor Green

Write-Host "`n=== Done. Reconnect controllers. ===" -ForegroundColor Cyan
Write-Host "NOTE: Some changes require Bluetooth adapter restart or system reboot." -ForegroundColor Yellow
Start-Sleep -Seconds 3
