# swap_to_hid.ps1 - Temporarily replace xinputhid with standard BT HID driver
# This gives our app direct HID access to the controllers (all buttons, triggers, gyro)
# Run as Administrator!
#
# What this does:
#   1. Renames xinputhid.inf so Windows can't use it
#   2. Removes the BTHENUM device nodes for our controllers
#   3. Scans for hardware changes - devices re-appear with standard hidbth driver
#   4. Controllers become standard HID devices (no longer Xbox/XInput)
#
# To revert: run revert_to_xinput.ps1

$ErrorActionPreference = "Stop"

Write-Host "=== Swap to Standard HID Driver ===" -ForegroundColor Cyan
Write-Host "This will temporarily disable Xbox mode for Legion Go 2 controllers." -ForegroundColor Yellow
Write-Host "Controllers will become standard HID devices (not XInput)." -ForegroundColor Yellow
Write-Host ""

# Check admin
$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Write-Host "[ERROR] Must run as Administrator!" -ForegroundColor Red
    pause
    exit 1
}

$infPath = "C:\Windows\INF\xinputhid.inf"
$pnfPath = "C:\Windows\INF\xinputhid.PNF"
$backupSuffix = ".z13go_bak"

# Check if already swapped
if (Test-Path "$infPath$backupSuffix") {
    Write-Host "[INFO] Already swapped! xinputhid.inf is already renamed." -ForegroundColor Green
    Write-Host "Run revert_to_xinput.ps1 to restore, or continue testing." -ForegroundColor Green
    pause
    exit 0
}

# Check xinputhid.inf exists
if (-not (Test-Path $infPath)) {
    Write-Host "[ERROR] xinputhid.inf not found at $infPath" -ForegroundColor Red
    pause
    exit 1
}

Write-Host ""
Write-Host "Step 1: Taking ownership of xinputhid.inf..." -ForegroundColor Cyan

# Take ownership and grant permissions
$null = takeown /f $infPath /a 2>&1
$null = icacls $infPath /grant "Administrators:F" 2>&1
if (Test-Path $pnfPath) {
    $null = takeown /f $pnfPath /a 2>&1
    $null = icacls $pnfPath /grant "Administrators:F" 2>&1
}

Write-Host "Step 2: Renaming xinputhid.inf..." -ForegroundColor Cyan

try {
    Rename-Item $infPath "$infPath$backupSuffix" -Force
    Write-Host "  xinputhid.inf -> xinputhid.inf$backupSuffix" -ForegroundColor Green
} catch {
    Write-Host "[ERROR] Failed to rename xinputhid.inf: $_" -ForegroundColor Red
    pause
    exit 1
}

if (Test-Path $pnfPath) {
    try {
        Rename-Item $pnfPath "$pnfPath$backupSuffix" -Force
        Write-Host "  xinputhid.PNF -> xinputhid.PNF$backupSuffix" -ForegroundColor Green
    } catch {
        Write-Host "[WARN] Could not rename PNF: $_" -ForegroundColor Yellow
    }
}

Write-Host ""
Write-Host "Step 3: Removing BTHENUM device nodes..." -ForegroundColor Cyan

# Find and remove our controller BTHENUM devices
$btDevices = Get-PnpDevice | Where-Object {
    $_.InstanceId -match "BTHENUM.*00001124.*045E.*02E0" -and $_.Status -eq "OK"
}

if ($btDevices) {
    foreach ($dev in $btDevices) {
        Write-Host "  Disabling: $($dev.InstanceId)" -ForegroundColor Yellow
        try {
            Disable-PnpDevice -InstanceId $dev.InstanceId -Confirm:$false -ErrorAction SilentlyContinue
        } catch {
            Write-Host "    Disable failed (may be OK): $_" -ForegroundColor DarkYellow
        }
    }

    Start-Sleep -Seconds 2

    foreach ($dev in $btDevices) {
        Write-Host "  Removing device node..." -ForegroundColor Yellow
        $result = pnputil /remove-device "$($dev.InstanceId)" 2>&1
        Write-Host "    $result" -ForegroundColor Gray
    }
} else {
    Write-Host "  No active BTHENUM XINPUT devices found (controllers may be disconnected)" -ForegroundColor Yellow
}

# Also remove HID child devices
$hidDevices = Get-PnpDevice -Class HIDClass | Where-Object {
    $_.InstanceId -match "045E.*02E0"
}
if ($hidDevices) {
    foreach ($dev in $hidDevices) {
        Write-Host "  Removing HID child: $($dev.InstanceId)" -ForegroundColor Yellow
        $result = pnputil /remove-device "$($dev.InstanceId)" 2>&1
        Write-Host "    $result" -ForegroundColor Gray
    }
}

Write-Host ""
Write-Host "Step 4: Scanning for hardware changes..." -ForegroundColor Cyan
$null = pnputil /scan-devices 2>&1
Write-Host "  Scan initiated. Waiting for controllers to reconnect..." -ForegroundColor Yellow

# Wait and check
for ($i = 1; $i -le 15; $i++) {
    Start-Sleep -Seconds 1
    Write-Host "  [$i/15s] Checking..." -NoNewline

    $newDevices = Get-PnpDevice -Class HIDClass -Status OK -ErrorAction SilentlyContinue | Where-Object {
        $_.InstanceId -match "045E.*02E0"
    }
    $newBt = Get-PnpDevice -ErrorAction SilentlyContinue | Where-Object {
        $_.InstanceId -match "BTHENUM.*00001124.*045E.*02E0" -and $_.Status -eq "OK"
    }

    if ($newBt) {
        Write-Host " BTHENUM device found!" -ForegroundColor Green

        foreach ($dev in $newBt) {
            $driverInf = Get-PnpDeviceProperty -InstanceId $dev.InstanceId -KeyName DEVPKEY_Device_DriverInfPath -ErrorAction SilentlyContinue
            $friendlyName = $dev.FriendlyName
            $driver = if ($driverInf -and $driverInf.Data) { $driverInf.Data } else { "unknown" }

            Write-Host "  Device: $friendlyName" -ForegroundColor Green
            Write-Host "  Driver: $driver" -ForegroundColor Magenta
            Write-Host "  InstanceId: $($dev.InstanceId)" -ForegroundColor Gray

            if ($driver -ne "xinputhid.inf") {
                Write-Host "  [SUCCESS] NOT using xinputhid! Direct HID access should work." -ForegroundColor Green
            } else {
                Write-Host "  [WARN] Still using xinputhid (cached?). May need reboot." -ForegroundColor Yellow
            }
        }

        if ($newDevices) {
            Write-Host ""
            Write-Host "  HID devices:" -ForegroundColor Cyan
            foreach ($dev in $newDevices) {
                Write-Host "    $($dev.InstanceId) - $($dev.FriendlyName)" -ForegroundColor Green
            }
        }
        break
    } else {
        Write-Host " not yet" -ForegroundColor Gray
    }
}

if (-not $newBt) {
    Write-Host ""
    Write-Host "[INFO] Controllers haven't reconnected yet." -ForegroundColor Yellow
    Write-Host "Try pressing a button on the controller to wake it up," -ForegroundColor Yellow
    Write-Host "or toggle Bluetooth off/on in Windows settings." -ForegroundColor Yellow
}

Write-Host ""
Write-Host "=== Done ===" -ForegroundColor Cyan
Write-Host "Now run the HID read probe or main app to test direct access." -ForegroundColor Green
Write-Host "To revert: run revert_to_xinput.ps1" -ForegroundColor Yellow
pause
