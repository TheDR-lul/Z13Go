# Diagnostic script: enumerate all device nodes for Legion Go 2 controllers
# Run as Administrator!

Write-Host "=== Legion Go 2 Controller Device Diagnostics ===" -ForegroundColor Cyan
Write-Host ""

# 1. Find all HID devices matching VID_045E PID_02E0
Write-Host "--- HID Devices (xinputhid-managed) ---" -ForegroundColor Yellow
$hidDevices = Get-PnpDevice -Class HIDClass -Status OK | Where-Object { $_.InstanceId -match "045E.*02E0" }

if ($hidDevices) {
    foreach ($dev in $hidDevices) {
        Write-Host "  InstanceId: $($dev.InstanceId)" -ForegroundColor Green
        Write-Host "  FriendlyName: $($dev.FriendlyName)"
        Write-Host "  Status: $($dev.Status)"

        # Get hardware IDs
        $hwIds = Get-PnpDeviceProperty -InstanceId $dev.InstanceId -KeyName DEVPKEY_Device_HardwareIds -ErrorAction SilentlyContinue
        if ($hwIds -and $hwIds.Data) {
            Write-Host "  HardwareIds:" -ForegroundColor Cyan
            foreach ($id in $hwIds.Data) {
                Write-Host "    $id"
            }
        }

        # Get compatible IDs
        $compIds = Get-PnpDeviceProperty -InstanceId $dev.InstanceId -KeyName DEVPKEY_Device_CompatibleIds -ErrorAction SilentlyContinue
        if ($compIds -and $compIds.Data) {
            Write-Host "  CompatibleIds:" -ForegroundColor Cyan
            foreach ($id in $compIds.Data) {
                Write-Host "    $id"
            }
        }

        # Get driver INF
        $driverInf = Get-PnpDeviceProperty -InstanceId $dev.InstanceId -KeyName DEVPKEY_Device_DriverInfPath -ErrorAction SilentlyContinue
        if ($driverInf -and $driverInf.Data) {
            Write-Host "  DriverINF: $($driverInf.Data)" -ForegroundColor Magenta
        }

        # Get driver service
        $driverSvc = Get-PnpDeviceProperty -InstanceId $dev.InstanceId -KeyName DEVPKEY_Device_Service -ErrorAction SilentlyContinue
        if ($driverSvc -and $driverSvc.Data) {
            Write-Host "  DriverService: $($driverSvc.Data)" -ForegroundColor Magenta
        }

        # Get parent device
        $parent = Get-PnpDeviceProperty -InstanceId $dev.InstanceId -KeyName DEVPKEY_Device_Parent -ErrorAction SilentlyContinue
        if ($parent -and $parent.Data) {
            Write-Host "  Parent: $($parent.Data)" -ForegroundColor DarkCyan
        }

        Write-Host ""
    }
} else {
    Write-Host "  No HID devices found for VID:045E PID:02E0" -ForegroundColor Red
}

# 2. Find BTHENUM devices (Bluetooth transport layer)
Write-Host "--- BTHENUM Devices (BT HID transport) ---" -ForegroundColor Yellow
$btDevices = Get-PnpDevice | Where-Object { $_.InstanceId -match "BTHENUM.*045E.*02E0" }

if ($btDevices) {
    foreach ($dev in $btDevices) {
        Write-Host "  InstanceId: $($dev.InstanceId)" -ForegroundColor Green
        Write-Host "  FriendlyName: $($dev.FriendlyName)"
        Write-Host "  Status: $($dev.Status) | Class: $($dev.Class)"

        $hwIds = Get-PnpDeviceProperty -InstanceId $dev.InstanceId -KeyName DEVPKEY_Device_HardwareIds -ErrorAction SilentlyContinue
        if ($hwIds -and $hwIds.Data) {
            Write-Host "  HardwareIds:" -ForegroundColor Cyan
            foreach ($id in $hwIds.Data) {
                Write-Host "    $id"
            }
        }

        $driverInf = Get-PnpDeviceProperty -InstanceId $dev.InstanceId -KeyName DEVPKEY_Device_DriverInfPath -ErrorAction SilentlyContinue
        if ($driverInf -and $driverInf.Data) {
            Write-Host "  DriverINF: $($driverInf.Data)" -ForegroundColor Magenta
        }

        $driverSvc = Get-PnpDeviceProperty -InstanceId $dev.InstanceId -KeyName DEVPKEY_Device_Service -ErrorAction SilentlyContinue
        if ($driverSvc -and $driverSvc.Data) {
            Write-Host "  DriverService: $($driverSvc.Data)" -ForegroundColor Magenta
        }

        Write-Host ""
    }
} else {
    Write-Host "  No BTHENUM devices found for 045E/02E0" -ForegroundColor Red
}

# 3. Find Bluetooth devices (higher level)
Write-Host "--- Bluetooth Devices ---" -ForegroundColor Yellow
$btDevicesAll = Get-PnpDevice -Class Bluetooth -Status OK -ErrorAction SilentlyContinue
if ($btDevicesAll) {
    foreach ($dev in $btDevicesAll) {
        if ($dev.FriendlyName -match "Xbox|Legion|Joy-Con|Controller|Gamepad") {
            Write-Host "  $($dev.FriendlyName)" -ForegroundColor Green
            Write-Host "    InstanceId: $($dev.InstanceId)"
        }
    }
} else {
    Write-Host "  No relevant Bluetooth devices found" -ForegroundColor Red
}
Write-Host ""

# 4. Check xinputhid.inf location
Write-Host "--- xinputhid.inf info ---" -ForegroundColor Yellow
$xinputInf = Get-WindowsDriver -Online -ErrorAction SilentlyContinue | Where-Object { $_.OriginalFileName -match "xinputhid" }
if ($xinputInf) {
    foreach ($drv in $xinputInf) {
        Write-Host "  Published: $($drv.Driver)"
        Write-Host "  Original: $($drv.OriginalFileName)"
        Write-Host "  ClassName: $($drv.ClassName)"
        Write-Host "  Version: $($drv.Version)"
        Write-Host "  Date: $($drv.Date)"
    }
} else {
    Write-Host "  xinputhid not found in driver store (trying alternate search)..."
    # Try direct file search
    if (Test-Path "C:\Windows\INF\xinputhid.inf") {
        Write-Host "  Found: C:\Windows\INF\xinputhid.inf" -ForegroundColor Green
    }
}

Write-Host ""
Write-Host "=== Done ===" -ForegroundColor Cyan
Write-Host "Copy-paste this output to share the results." -ForegroundColor Gray
pause
