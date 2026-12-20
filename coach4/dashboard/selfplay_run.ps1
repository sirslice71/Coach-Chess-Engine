<#
Runs Codex's self-play generator for the dashboard's Start button, in its own
minimized "Coach self-play" window, and keeps a log of what run_datagen.ps1
says (the generator's own progress goes to the window, and its counts to the
run folder's checkpoint.json, which the dashboard reads).
Ctrl+C in this window, or the dashboard's Stop, drains the games in progress
and marks the run COMPLETE.
#>
param(
    [Parameter(Mandatory = $true)][string]$DatagenRepo,
    [Parameter(Mandatory = $true)][string]$BestNet,
    [Parameter(Mandatory = $true)][string]$Data,
    [double]$Minutes = 0,
    [long]$MaxPositions = 0,
    [switch]$ResumeLatest,
    [Parameter(Mandatory = $true)][string]$LogDir
)
$ErrorActionPreference = "Stop"
$Host.UI.RawUI.WindowTitle = "Coach self-play"
New-Item -ItemType Directory -Force -Path $LogDir | Out-Null
$log = [IO.Path]::Combine($LogDir, "selfplay-" + (Get-Date -Format "yyyyMMdd-HHmmss") + ".log")
Start-Transcript -Path $log | Out-Null
$code = 0
try {
    $launcher = [IO.Path]::Combine($DatagenRepo, "coach4", "pack", "run_datagen.ps1")
    if (-not (Test-Path -LiteralPath $launcher)) { throw "Codex's launcher is missing: $launcher" }
    $params = @{ Repo = $DatagenRepo; BestNet = $BestNet; Data = $Data }
    if ($Minutes -gt 0) { $params.Minutes = $Minutes }
    if ($MaxPositions -gt 0) { $params.MaxPositions = $MaxPositions }
    if ($ResumeLatest) { $params.ResumeLatest = $true }
    Write-Host ("Self-play started from the dashboard: " + (($params.GetEnumerator() | Sort-Object Name | ForEach-Object { "-$($_.Name) $($_.Value)" }) -join " "))
    & $launcher @params
    Write-Host "Self-play finished."
} catch {
    $code = 1
    Write-Host ("Self-play stopped with an error: " + $_.Exception.Message) -ForegroundColor Red
} finally {
    Stop-Transcript | Out-Null
}
exit $code
