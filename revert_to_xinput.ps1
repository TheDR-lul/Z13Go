# revert_to_xinput.ps1 - Restore xinputhid driver for Xbox/XInput mode
# Run as Administrator!
#
# Reverts the changes made by swap_to_hid.ps1:
#   1. Restores xinputhid.inf from backup
#   2. Removes current device nodes
#   3. Scans for hardware changes - devices re-appear with xinputhid driver
#   4. Controllers become Xbox gamepads again (XInput works)

$ErrorActionPreference = "Stop"

Write-Host "=== Revert to xinputhid (Xbox/XInput mode) ===" -ForegroundColor Cyan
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

# Check if backup exists
if (-not (Test-Path "$infPath$backupSuffix")) {
    if (Test-Path $infPath) {
        Write-Host "[INFO] xinputhid.inf is already in place. Nothing to revert." -ForegroundColor Green
    } else {
        Write-Host "[ERROR] Neither xinputhid.inf nor backup found!" -ForegroundColor Red
        Write-Host "You may need to run 'sfc /scannow' to restore system files." -ForegroundColor Yellow
    }
    pause
    exit 0
}

Write-Host "Step 1: Restoring xinputhid.inf from backup..." -ForegroundColor Cyan

try {
    if (Test-Path $infPath) {
        Remove-Item $infPath -Force
    }
    Rename-Item "$infPath$backupSuffix" $infPath -Force
    Write-Host "  xinputhid.inf restored" -ForegroundColor Green
} catch {
    Write-Host "[ERROR] Failed to restore: $_" -ForegroundColor Red
    pause
    exit 1
}

if (Test-Path "$pnfPath$backupSuffix") {
    try {
        if (Test-Path $pnfPath) {
            Remove-Item $pnfPath -Force
        }
        Rename-Item "$pnfPath$backupSuffix" $pnfPath -Force
        Write-Host "  xinputhid.PNF restored" -ForegroundColor Green
    } catch {
        Write-Host "[WARN] Could not restore PNF: $_" -ForegroundColor Yellow
    }
}

Write-Host ""
Write-Host "Step 2: Removing current device nodes..." -ForegroundColor Cyan

$btDevices = Get-PnpDevice | Where-Object {
    $_.InstanceId -match "BTHENUM.*00001124.*045E.*02E0"
}

if ($btDevices) {
    foreach ($dev in $btDevices) {
        Write-Host "  Disabling: $($dev.FriendlyName)" -ForegroundColor Yellow
        try {
            Disable-PnpDevice -InstanceId $dev.InstanceId -Confirm:$false -ErrorAction SilentlyContinue
        } catch {}
    }

    Start-Sleep -Seconds 2

    foreach ($dev in $btDevices) {
        $null = pnputil /remove-device "$($dev.InstanceId)" 2>&1
    }
}

# Also remove HID children
$hidDevices = Get-PnpDevice -Class HIDClass | Where-Object {
    $_.InstanceId -match "045E.*02E0"
}
if ($hidDevices) {
    foreach ($dev in $hidDevices) {
        $null = pnputil /remove-device "$($dev.InstanceId)" 2>&1
    }
}

Write-Host ""
Write-Host "Step 3: Scanning for hardware changes..." -ForegroundColor Cyan
$null = pnputil /scan-devices 2>&1

Write-Host "  Waiting for controllers to reconnect with xinputhid..." -ForegroundColor Yellow
for ($i = 1; $i -le 15; $i++) {
    Start-Sleep -Seconds 1
    Write-Host "  [$i/15s] Checking..." -NoNewline

    $newBt = Get-PnpDevice -ErrorAction SilentlyContinue | Where-Object {
        $_.InstanceId -match "BTHENUM.*00001124.*045E.*02E0" -and $_.Status -eq "OK"
    }

    if ($newBt) {
        Write-Host " Found!" -ForegroundColor Green
        foreach ($dev in $newBt) {
            $driverInf = Get-PnpDeviceProperty -InstanceId $dev.InstanceId -KeyName DEVPKEY_Device_DriverInfPath -ErrorAction SilentlyContinue
            $driver = if ($driverInf -and $driverInf.Data) { $driverInf.Data } else { "unknown" }
            Write-Host "  $($dev.FriendlyName) - Driver: $driver" -ForegroundColor Green
        }
        break
    } else {
        Write-Host " not yet" -ForegroundColor Gray
    }
}

Write-Host ""
Write-Host "=== Reverted to xinputhid ===" -ForegroundColor Cyan
Write-Host "Controllers should now work as Xbox gamepads (XInput) again." -ForegroundColor Green
Write-Host "If they don't appear, press a button on each controller or toggle Bluetooth." -ForegroundColor Yellow
pause
