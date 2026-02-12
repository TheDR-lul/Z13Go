# Fix Bluetooth power management to prevent controller disconnects
# Run as Administrator!

Write-Host "=== Bluetooth Power Management Fix ===" -ForegroundColor Cyan
Write-Host ""

# 1. Find the Bluetooth adapter
$btAdapter = Get-PnpDevice -FriendlyName '*Bluetooth*Adapter*' -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'OK' }
if (-not $btAdapter) {
    $btAdapter = Get-PnpDevice | Where-Object { $_.FriendlyName -match 'Bluetooth' -and $_.Class -eq 'Bluetooth' -and $_.Status -eq 'OK' } | Select-Object -First 1
}

if ($btAdapter) {
    Write-Host "Found BT adapter: $($btAdapter.FriendlyName)" -ForegroundColor Green
    Write-Host "  InstanceId: $($btAdapter.InstanceId)"
    
    # Check USB parent for power management
    $usbParent = $btAdapter.InstanceId -replace '\\[^\\]+$', ''
    Write-Host "  Looking for USB parent..."
} else {
    Write-Host "BT adapter not found via PnpDevice" -ForegroundColor Yellow
}

Write-Host ""

# 2. Find USB hubs and disable selective suspend
Write-Host "--- USB Hub Power Management ---" -ForegroundColor Cyan
$usbHubs = Get-PnpDevice -Class USB -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'OK' -and ($_.FriendlyName -match 'Hub' -or $_.FriendlyName -match 'Bluetooth') }
foreach ($hub in $usbHubs) {
    Write-Host "  $($hub.FriendlyName) | $($hub.InstanceId)"
}

Write-Host ""

# 3. Check power plans
Write-Host "--- USB Selective Suspend Setting ---" -ForegroundColor Cyan
$activePlan = powercfg /getactivescheme
Write-Host "Active plan: $activePlan"

# USB selective suspend: GUID 2a737441-1930-4402-8d77-b2bebba308a3 under 2e6b7a5-fedc-48ba-8a02-10f7f885f3e0
$subgroup = "2a737441-1930-4402-8d77-b2bebba308a3"
$setting = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226"
Write-Host ""
Write-Host "Current USB selective suspend:" -ForegroundColor Yellow
powercfg /query SCHEME_CURRENT $subgroup $setting

Write-Host ""
Write-Host "--- Disabling USB Selective Suspend ---" -ForegroundColor Green
# 0 = Disabled, 1 = Enabled
powercfg /setacvalue SCHEME_CURRENT $subgroup $setting 0
powercfg /setdcvalue SCHEME_CURRENT $subgroup $setting 0
powercfg /setactive SCHEME_CURRENT
Write-Host "USB Selective Suspend DISABLED for AC and DC power" -ForegroundColor Green

Write-Host ""
Write-Host "--- Bluetooth Connection Parameters ---" -ForegroundColor Cyan

# 4. Check Xbox controller devices
Write-Host ""
Write-Host "--- Legion Controllers ---" -ForegroundColor Cyan
$legion = Get-PnpDevice -FriendlyName '*Legion*' -ErrorAction SilentlyContinue
foreach ($dev in $legion) {
    Write-Host "  $($dev.FriendlyName) | Status: $($dev.Status) | $($dev.InstanceId)"
}

Write-Host ""
Write-Host "--- Xbox Controller Devices ---" -ForegroundColor Cyan
$xbox = Get-PnpDevice -FriendlyName '*Xbox*' -ErrorAction SilentlyContinue
foreach ($dev in $xbox) {
    Write-Host "  $($dev.FriendlyName) | Status: $($dev.Status) | $($dev.InstanceId)"
}

Write-Host ""
Write-Host "Done. Restart Bluetooth connections to apply changes." -ForegroundColor Green
Write-Host "If the problem persists, also check Device Manager -> Bluetooth adapter -> Power Management -> uncheck 'Allow this device to be turned off to save power'" -ForegroundColor Yellow
