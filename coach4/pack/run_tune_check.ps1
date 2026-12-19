<#
Coach 4.0 search re-tune check: the re-tune engine with the tuned settings
against the same engine with today's settings, same net, so the settings
are the only difference. The tuned settings come from the newest
search-tune\run-*\TUNE-RESULTS.txt (or -Options "Tune_A=1;Tune_B=2").

Rules: fastchess, 8moves_v3 in random order, Hash 16, OpeningVariety off,
18 games at once, at most 1,500 opening pairs (3,000 games), SPRT elo0=0
elo1=5 (normalized Elo, 5% error each way), stopping when it decides; at the
cap without a decision, the 3.x rule (over 50% pass).

Run: RUN_TUNE_CHECK_10s.cmd, then RUN_TUNE_CHECK_60s.cmd if it passes.
#>
param(
    [string]$TC = "10+0.1",
    [int]$Concurrency = 18,
    [int]$Pairs = 1500,
    [string]$Sprt = "elo0=0 elo1=5 alpha=0.05 beta=0.05",
    [string]$Options = ""
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$tuneDir = Join-Path $here "search-tune"
$exe = Join-Path $tuneDir "coach4-tune.exe"
if (-not (Test-Path $exe)) { throw "No re-tune engine yet: run RUN_SEARCH_TUNE.cmd first." }

$results = Get-ChildItem -Path $tuneDir -Filter TUNE-RESULTS.txt -Recurse -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $Options) {
    if (-not $results) { throw "No TUNE-RESULTS.txt yet: run RUN_SEARCH_TUNE.cmd first." }
    $Options = (Get-Content $results.FullName | Where-Object { $_ -match '^Tune_' } | Select-Object -Last 1)
    if (-not $Options) { throw "No settings line in $($results.FullName)" }
    Write-Host "Tuned settings from $($results.FullName)" -ForegroundColor Cyan
    Get-Content $results.FullName | Select-Object -First 1 | ForEach-Object { Write-Host $_ -ForegroundColor Cyan }
}
# The net the run tuned with (the run folder is named after it).
$config = if ($results) { Join-Path $results.DirectoryName "config.txt" } else { "" }
$net = if ($config -and (Test-Path $config)) { ((Get-Content $config | Where-Object { $_ -like "net *" } | Select-Object -First 1) -replace '^net ', '') } else { "" }
if (-not $net -or -not (Test-Path $net -PathType Leaf)) { throw "Could not find the net the settings were tuned with ($net)." }
$netTag = (Get-FileHash -Algorithm SHA256 $net).Hash.ToLower().Substring(0, 8)
Write-Host "Net: $net" -ForegroundColor Cyan

$probe = "uci`nquit`n" | & $exe 2>&1 | Out-String
if ($probe -notmatch "option name Tune_") { throw "$exe is not a re-tune engine." }
$optHash = [BitConverter]::ToString((New-Object Security.Cryptography.SHA256Managed).ComputeHash([Text.Encoding]::UTF8.GetBytes($Options))).Replace("-", "").Substring(0, 8).ToLower()

Copy-Item -Force $exe (Join-Path $here "coach4-tune-check.exe")
& (Join-Path $here "run_pack.ps1") -TC $TC `
    -CandidateExe "coach4-tune-check.exe" -CandidateName "tuned" -CandidateOption "EvalFile=$net;$Options" `
    -BaselineExe "coach4-tune-check.exe" -BaselineName "current" -BaselineOption "EvalFile=$net" `
    -Tag "tune_$($netTag)_$optHash" -Concurrency $Concurrency -Pairs $Pairs -Sprt $Sprt -Unattended
