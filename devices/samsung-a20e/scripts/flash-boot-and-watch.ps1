# Flash a boot image with Heimdall, then watch for 30 s for any new USB device
# (the phone's USB network appears if the kernel and initramfs come up).
param([Parameter(Mandatory)] [string] $Image, [int] $Seconds = 30)
$root = (Resolve-Path "$PSScriptRoot/../../..").Path  # repository root
& "$root\tools\heimdall.exe" flash --BOOT $Image 2>&1 | ForEach-Object { "$_" } |
    Select-String -NotMatch '^\s*$|%|Copyright|free of charge|Heimdall v' | Select-Object -Last 4
$base = @{}; Get-PnpDevice -PresentOnly | ForEach-Object { $base[$_.InstanceId] = 1 }
$seen = @{}
for ($i = 0; $i -lt ($Seconds / 2); $i++) {
    Get-PnpDevice -PresentOnly | Where-Object { -not $base[$_.InstanceId] -and -not $seen[$_.InstanceId] } |
        ForEach-Object { $seen[$_.InstanceId] = 1; "$((Get-Date).ToString('HH:mm:ss')) NEW $($_.FriendlyName) | $($_.InstanceId)" }
    Start-Sleep 2
}
"watch done, ping 172.16.42.1: $(Test-Connection 172.16.42.1 -Count 1 -Quiet)"
