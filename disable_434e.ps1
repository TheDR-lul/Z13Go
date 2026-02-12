$dev = Get-PnpDevice | Where-Object { $_.InstanceId -match 'A05A5F08434E' -and $_.FriendlyName -match 'XINPUT' -and $_.Status -eq 'OK' }
if ($dev) {
    Disable-PnpDevice -InstanceId $dev.InstanceId -Confirm:$false
    Write-Host "Disabled $($dev.InstanceId)"
} else {
    Write-Host "Not found or already disabled"
}
Start-Sleep -Seconds 2
