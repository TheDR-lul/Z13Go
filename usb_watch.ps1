# Monitor USB device changes in real-time
# Run this, THEN plug in the controller
Write-Host "=== USB Device Watcher ===" -ForegroundColor Cyan
Write-Host "Watching for new USB/HID devices. Plug in the controller NOW." -ForegroundColor Yellow
Write-Host "Press Ctrl+C to stop." -ForegroundColor Gray
Write-Host ""

# Snapshot current devices
$before = Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Select-Object InstanceId

$i = 0
while ($true) {
    $i++
    $now = Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Select-Object InstanceId
    
    # Find new devices
    $newDevs = $now | Where-Object { $_.InstanceId -notin $before.InstanceId }
    foreach ($d in $newDevs) {
        $full = Get-PnpDevice -InstanceId $d.InstanceId -ErrorAction SilentlyContinue
        Write-Host "[$(Get-Date -Format 'HH:mm:ss')] NEW: $($full.FriendlyName) [$($full.Class)] $($full.Status) | $($d.InstanceId)" -ForegroundColor Green
    }
    
    # Find removed devices
    $goneDevs = $before | Where-Object { $_.InstanceId -notin $now.InstanceId }
    foreach ($d in $goneDevs) {
        Write-Host "[$(Get-Date -Format 'HH:mm:ss')] GONE: $($d.InstanceId)" -ForegroundColor Red
    }
    
    $before = $now
    
    if ($i % 10 -eq 0) {
        Write-Host "[$(Get-Date -Format 'HH:mm:ss')] ... watching (scan #$i)" -ForegroundColor Gray
    }
    
    Start-Sleep -Seconds 2
}
