<#
Restarts the dashboard after its Update button checked out a newer commit:
writes data.js once (stopping the old updater), then starts the updater and
the control helper again (the new helper stops the old one). Started by
control_server.ps1 as its own process, so it outlives the old helper.
#>
param(
    [Parameter(Mandatory = $true)][string]$Repo,
    [Parameter(Mandatory = $true)][string]$Data,
    [Parameter(Mandatory = $true)][string]$DatagenRepo,
    [int]$Port = 8765,
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Branch = "coach4/dashboard"
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$shellExe = (Get-Process -Id $PID).Path
$onWindows = ([Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT)
Start-Sleep -Seconds 1
$updater = [IO.Path]::Combine($here, "update_dashboard.ps1")
$control = [IO.Path]::Combine($here, "control_server.ps1")
& $shellExe -NoProfile -ExecutionPolicy Bypass -File $updater -Repo $Repo -Data $Data -Out $Out -Once -FetchMinutes 0 -StopOthers | Out-Null
$loop = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ('"' + $updater + '"'), "-Repo", ('"' + $Repo + '"'), "-Data", ('"' + $Data + '"'), "-Out", ('"' + $Out + '"'), "-StatusBranch", $Branch)
$ctl = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ('"' + $control + '"'), "-Repo", ('"' + $Repo + '"'), "-Data", ('"' + $Data + '"'),
    "-DatagenRepo", ('"' + $DatagenRepo + '"'), "-Port", "$Port", "-Out", ('"' + $Out + '"'), "-Branch", $Branch, "-StopOthers")
if ($onWindows) {
    Start-Process -FilePath $shellExe -ArgumentList $loop -WindowStyle Minimized | Out-Null
    Start-Process -FilePath $shellExe -ArgumentList $ctl -WindowStyle Minimized | Out-Null
} else {
    Start-Process -FilePath $shellExe -ArgumentList $loop | Out-Null
    Start-Process -FilePath $shellExe -ArgumentList $ctl | Out-Null
}
