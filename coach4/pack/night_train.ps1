<#
Overnight: train one net from scratch, then play it against the best net.

1. Waits until nothing else has run for 3 minutes in a row (matches, training,
   self-play, relabels, label checks), so training never shares the PC with a
   match. Start it after any match that should finish first.
2. Works out the disk the checkpoints need (one every 10 superbatches, about
   4.5 times raw.bin each) and stops before training unless that much plus
   -MinFreeGB is free on the data drive.
3. Trains with this branch's trainer (Jan+Feb Leela data by default), the
   same settings as the earlier q2048 runs: QB 128, clip 0.99, WDL 0.3.
4. Plays the last checkpoint against the net in BEST_NET.txt at 8+0.1 with
   -AutoPromote: no questions, a pass or a soft pass becomes the best net, and
   run_pack logs the match with its Elo figures.
A run id with checkpoints already on disk is refused (nothing is overwritten).

Run:
  powershell -NoProfile -ExecutionPolicy Bypass -File .\night_train.ps1 -Id q2048-2m-sb640 -Width 2048 -Superbatches 640
Options: -Data "<file>+<file>"  -Out G:\nnue-data\checkpoints-night  -Threads 6
         -Wdl 0.3  -TC 8+0.1  -MinFreeGB 3
         -OutputBuckets 8  (the 5.0 net format: 8 output rows chosen by material.
                            Such a net is matched against the best net but never
                            promoted, because the 4.0.x engine and scripts in
                            G:\coach4 cannot load it; see run_net_vs_net -NoPromote)
         -BuildTrainer     (build this worktree's CUDA trainer first)
#>
param(
    [Parameter(Mandatory = $true)][string]$Id,
    [Parameter(Mandatory = $true)][int]$Width,
    [Parameter(Mandatory = $true)][int]$Superbatches,
    [string]$Data = "G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack+G:\nnue-data\test80-2024-02-feb-2tb7p.min-v2.v6.binpack",
    [string]$Out = "G:\nnue-data\checkpoints-night",
    [int]$Threads = 6,
    [string]$Wdl = "0.3",
    [string]$TC = "8+0.1",
    [double]$MinFreeGB = 3,
    [int]$OutputBuckets = 1,
    [switch]$BuildTrainer,
    [string]$SharedPack = "G:\coach4\coach4\pack"
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $here "..\..")).Path

function Wait-Idle {
    $pattern = 'deep_rescore|net_drift|label_conflicts|run_finetune|relabel|run_datagen|run_search_option|run_(pack|nnue_pack|net_vs_net|calibration|tune_check|search_tune|loss_mining|history|mix_test|clocklead)|overnight\.ps1|make_shape_json|night_finetune'
    $idle = 0
    $said = $false
    while ($idle -lt 3) {
        $busy = @(Get-Process -Name fastchess, cargo, rustc, coach4-trainer, coach4-datagen, trainer, datagen, coach4-spsa, loss_miner, stockfish* -ErrorAction SilentlyContinue) +
            @(Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and $_.CommandLine -match $pattern })
        if ($busy.Count) {
            if ($idle -gt 0 -or -not $said) { Write-Host ("Waiting for: " + (($busy | ForEach-Object { if ($_.ProcessName) { $_.ProcessName } else { $_.Name } } | Sort-Object -Unique) -join ", ")); $said = $true }
            $idle = 0
        } else { $idle++ }
        Start-Sleep 60
    }
}

if ($Width -lt 16 -or $Width -gt 4096 -or $Width % 16 -ne 0) { throw "Width must be a multiple of 16 from 16 to 4096." }
foreach ($part in ($Data -split '\+')) { if (-not (Test-Path -LiteralPath $part -PathType Leaf)) { throw "Training data missing: $part" } }
if ($OutputBuckets -ne 1 -and $OutputBuckets -ne 8) { throw "-OutputBuckets must be 1 or 8." }
$trainer = Join-Path $repo "coach4\trainer\target\release\coach4-trainer.exe"
if ($BuildTrainer) {
    Write-Host "Building the CUDA trainer in $(Join-Path $repo 'coach4\trainer') ..." -ForegroundColor Cyan
    Push-Location (Join-Path $repo "coach4\trainer")
    try {
        & cargo build --release --locked --features cuda
        if ($LASTEXITCODE -ne 0) { throw "Trainer build failed" }
    } finally { Pop-Location }
}
if (-not (Test-Path -LiteralPath $trainer)) { throw "Trainer not built: $trainer (add -BuildTrainer)" }
if (-not (Test-Path -LiteralPath $Out)) { New-Item -ItemType Directory -Path $Out | Out-Null }
$existing = @(Get-ChildItem -LiteralPath $Out -Directory -Filter "$Id-*" -ErrorAction SilentlyContinue | Where-Object { $_.Name -match ('^' + [regex]::Escape($Id) + '-\d+$') })
if ($existing.Count) { throw "Run $Id already has checkpoints in $Out ($($existing[0].Name)); refusing to overwrite." }

Write-Host "Waiting until nothing else has run for 3 minutes in a row ..." -ForegroundColor Cyan
Wait-Idle
Write-Host ("Starting at " + (Get-Date -Format "HH:mm")) -ForegroundColor Cyan

$rawBytes = ((769 + 2 * $OutputBuckets) * [long]$Width + $OutputBuckets) * 4
$checkpoints = [math]::Ceiling($Superbatches / 10)
$needGB = [math]::Round($checkpoints * 4.5 * $rawBytes / 1GB, 1)
$drive = (Get-Item -LiteralPath $Out).PSDrive
$freeGB = [math]::Round($drive.Free / 1GB, 1)
Write-Host "Disk: $checkpoints checkpoints need about $needGB GB; $freeGB GB free on $($drive.Name): (keeping $MinFreeGB GB spare)."
if ($freeGB -lt $needGB + $MinFreeGB) { throw "Not enough free space on $($drive.Name): ($freeGB GB free, need $needGB GB plus $MinFreeGB GB spare); nothing trained." }

Write-Host "Training $Id : width $Width, $OutputBuckets output bucket(s), $Superbatches superbatches, WDL $Wdl, data $Data" -ForegroundColor Cyan
Push-Location (Join-Path $repo "coach4\trainer")
try {
    & $trainer train $Data --id $Id --superbatches "$Superbatches" --threads "$Threads" --hidden "$Width" --qb 128 --l1-clip 0.99 --wdl $Wdl --out $Out --output-buckets "$OutputBuckets"
    if ($LASTEXITCODE -ne 0) { throw "Training failed: $Id" }
} finally { Pop-Location }
$new = Join-Path $Out "$Id-$Superbatches\quantised.bin"
if (-not (Test-Path -LiteralPath $new)) { throw "Trained net missing: $new" }
Write-Host ("Training done at " + (Get-Date -Format "HH:mm")) -ForegroundColor Cyan

if ($OutputBuckets -gt 1) {
    # This worktree has no BEST_NET.txt, fastchess or book of its own: use the shared pack's.
    $best = (Get-Content -LiteralPath (Join-Path $SharedPack "BEST_NET.txt") -TotalCount 1).Trim().Trim('"')
    if (-not [IO.Path]::IsPathRooted($best)) { $best = Join-Path $SharedPack $best }
    $find = {
        param($name)
        foreach ($p in @((Join-Path $here $name), (Join-Path $SharedPack $name), (Join-Path "G:\nnue-data" $name))) {
            if (Test-Path -LiteralPath $p -PathType Leaf) { return (Resolve-Path -LiteralPath $p).Path }
        }
        throw "Could not find $name next to this script, in $SharedPack or in G:\nnue-data"
    }
    $fastchess = & $find "fastchess.exe"
    $book = & $find "8moves_v3.pgn"
    Write-Host "Playing $Id against the best net $best at $TC (a 5.0-format net: measured and logged, never promoted) ..." -ForegroundColor Cyan
    & (Join-Path $here "run_net_vs_net.ps1") -New $new -Old $best -TC $TC -NoPromote -FastChess $fastchess -Book $book
    $newSha = (Get-FileHash -Algorithm SHA256 -LiteralPath $new).Hash.ToLower().Substring(0, 8)
    $oldSha = (Get-FileHash -Algorithm SHA256 -LiteralPath $best).Hash.ToLower().Substring(0, 8)
    $match = Join-Path $here ("matches\net_" + $newSha + "_vs_" + $oldSha + "_" + $TC.Replace("+", "p").Replace(".", ""))
    $shared = Join-Path $SharedPack "history"
    if ((Test-Path -LiteralPath (Join-Path $match "SUMMARY.txt")) -and (Test-Path -LiteralPath $shared)) {
        & (Join-Path $here "elo_history.ps1") -FromMatch $match -HistoryDir $shared -Quiet
        Write-Host "Also logged in $shared" -ForegroundColor Cyan
    }
} else {
    Write-Host "Playing $Id against the best net at $TC (a pass or soft pass becomes the best net) ..." -ForegroundColor Cyan
    & (Join-Path $here "run_net_vs_net.ps1") -New $new -TC $TC -AutoPromote
}
Write-Host ("Finished at " + (Get-Date -Format "HH:mm")) -ForegroundColor Cyan
