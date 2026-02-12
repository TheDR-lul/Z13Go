Get-PnpDevice | Where-Object {
    $_.FriendlyName -eq 'Bluetooth XINPUT-compatible input device' -and
    $_.InstanceId -match '045E.*02E0' -and
    $_.Status -eq 'OK'
} | ForEach-Object {
    Write-Host "Disabling: $($_.InstanceId)"
    Disable-PnpDevice -InstanceId $_.InstanceId -Confirm:$false
    Write-Host "Done."
}
Write-Host "All done. Press Enter to close."
Read-Host
