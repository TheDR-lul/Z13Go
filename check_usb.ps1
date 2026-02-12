Write-Host "=== USB HID Devices ===" -ForegroundColor Cyan
Get-PnpDevice -Class HIDClass -Status OK | Where-Object { $_.InstanceId -match 'USB' } | Select-Object FriendlyName, InstanceId | Format-Table -AutoSize

Write-Host "`n=== Other USB Devices ===" -ForegroundColor Cyan
Get-PnpDevice -Status OK | Where-Object { $_.InstanceId -match 'USB' -and $_.Class -notin @('HIDClass','USB','Monitor','Camera','AudioEndpoint') } | Select-Object Class, FriendlyName, InstanceId | Format-Table -AutoSize

Write-Host "`n=== Recent USB Events (last 60 seconds) ===" -ForegroundColor Cyan
Get-PnpDevice | Where-Object { $_.InstanceId -match 'USB' -and $_.Status -eq 'OK' } | Sort-Object -Property InstanceId | Select-Object -First 30 Status, Class, FriendlyName | Format-Table -AutoSize
