<#
Coach loss mining: the turning point of every game Coach lost, found with
Stockfish 19, as a CSV and an EPD test set for later study or training.

Reads the games Coach lost in the gauntlet (pack\matches\gauntlet) and the
calibration matches (pack\calibration\matches) of the pack checkout, scores
every position from Coach's first own move with Stockfish 19 (small node
count), picks the Coach move after which its expected score fell most, and
looks at that move again with more nodes and Stockfish's best move.

It waits first while a match, tune, training run, self-play run or any pack
script is still going on this PC, so it can be started at any time.

Output, in G:\nnue-data\loss-mining\run-<date-time>\ (or -Out):
  turning-points.csv   one row per lost game: FEN, move played, Stockfish's
                       move, Stockfish's score before and after (Coach's
                       view), expected score before and after, kind (blunder,
                       gradual, no clear mistake, lost before Coach's first
                       move), phase, opponent, Coach's clock and time used
  turning-points.epd   the blunder and gradual positions, Stockfish's move as bm
  summary.txt          by opponent and by phase

Stockfish: -Stockfish, else the one Stockfish 19 exe in
G:\nnue-data\stockfish-19 (where the self-play launcher keeps it); it must
say "id name Stockfish 19". Each job runs Stockfish on 1 thread with Hash 64.

Run (Command Prompt):
  powershell -NoProfile -ExecutionPolicy Bypass -File G:\coach4-clocklead\coach4\pack\run_loss_mining.ps1 -Main G:\coach4
Options: -Main <pack checkout>  -Data G:\nnue-data  -Out <folder>  -Stockfish <exe>
         -Jobs 16  -QuickNodes 150000  -DeepNodes 3000000  -NoWait
#>
param(
    [string]$Main = "",
    [string]$Data = "G:\nnue-data",
    [string]$Out = "",
    [string]$Stockfish = "",
    [int]$Jobs = 16,
    [long]$QuickNodes = 150000,
    [long]$DeepNodes = 3000000,
    [switch]$NoWait
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $here "..\..")).Path

# ---- The pack checkout ----
if ($Main) {
    if (-not (Test-Path (Join-Path $Main "coach4\pack") -PathType Container)) { throw "-Main $Main has no coach4\pack folder." }
    $mainRepo = (Resolve-Path $Main).Path
} else { $mainRepo = $repo }
$mainPack = Join-Path $mainRepo "coach4\pack"
Write-Host "Pack checkout: $mainRepo" -ForegroundColor Cyan

# ---- Wait for anything else that uses the CPU ----
function Get-Busy {
    $busy = @()
    $procs = Get-Process -Name fastchess, coach4-spsa, coach4-datagen, coach4-trainer -ErrorAction SilentlyContinue
    if ($procs) { $busy += ($procs | ForEach-Object { $_.ProcessName } | Sort-Object -Unique) }
    $scripts = 'run_clocklead_gauntlet|run_clocklead_pack|run_pack|run_tune_check|run_calibration|run_datagen|run_search_tune|run_net_vs_net|run_nnue_pack|overnight'
    foreach ($p in (Get-CimInstance Win32_Process -Filter "Name='powershell.exe' OR Name='pwsh.exe'" -ErrorAction SilentlyContinue)) {
        if ($p.ProcessId -eq $PID) { continue }
        if ($p.CommandLine -and $p.CommandLine -match "($scripts)\.ps1") { $busy += $Matches[1] }
    }
    return @($busy | Sort-Object -Unique)
}
if (-not $NoWait) {
    $waited = $false
    while ($true) {
        $busy = Get-Busy
        if (-not $busy) { break }
        if (-not $waited) {
            Write-Host ("Waiting for {0} to finish (checking every minute) ..." -f ($busy -join ", ")) -ForegroundColor Yellow
            $waited = $true
        }
        Start-Sleep -Seconds 60
    }
    if ($waited) { Write-Host "The PC is free; starting." -ForegroundColor Green }
}

# ---- Stockfish 19 ----
if (-not $Stockfish) {
    $cache = Join-Path $Data "stockfish-19"
    $hits = @(Get-ChildItem -LiteralPath $cache -Filter "*stockfish*.exe" -File -Recurse -ErrorAction SilentlyContinue)
    if ($hits.Count -eq 0) { throw "No Stockfish exe in $cache. Give -Stockfish <path to Stockfish 19>." }
    if ($hits.Count -gt 1) { throw ("Several Stockfish exes in {0}; give -Stockfish with one of: {1}" -f $cache, (($hits | ForEach-Object FullName) -join ", ")) }
    $Stockfish = $hits[0].FullName
}
$Stockfish = (Resolve-Path $Stockfish).Path
$identity = @("uci", "quit") | & $Stockfish
$name = $identity | Where-Object { $_ -match '^id name Stockfish 19(?:$| )' } | Select-Object -First 1
if (-not $name) { throw ("$Stockfish must say 'id name Stockfish 19'. It said: " + (($identity | Where-Object { $_ -like "id name *" }) -join ", ")) }
Write-Host "$($name -replace '^id name ', '') at $Stockfish (SHA-256 $((Get-FileHash -Algorithm SHA256 $Stockfish).Hash.ToLower()))" -ForegroundColor Cyan

# ---- loss_miner ----
$build = Join-Path $here "build"
New-Item -ItemType Directory -Force -Path $build | Out-Null
$manifest = Join-Path $repo "coach4\tools\loss_miner\Cargo.toml"
Write-Host "Building loss_miner ..." -ForegroundColor Cyan
& cargo build --release --locked --manifest-path $manifest --target-dir (Join-Path $build "target-loss-miner")
if ($LASTEXITCODE -ne 0) { throw "cargo build of loss_miner failed" }
$miner = Join-Path $build "target-loss-miner\release\loss_miner.exe"

# ---- The games ----
$dirs = @((Join-Path $mainPack "matches\gauntlet"), (Join-Path $mainPack "calibration\matches")) | Where-Object { Test-Path $_ }
if (-not $dirs) { throw "No gauntlet or calibration matches in $mainPack yet." }
foreach ($d in $dirs) { Write-Host "Games from: $d" -ForegroundColor Cyan }

if (-not $Out) { $Out = Join-Path $Data ("loss-mining\run-" + (Get-Date -Format "yyyyMMdd-HHmm")) }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$minerArgs = @("--turning-points")
foreach ($d in $dirs) { $minerArgs += @("--pgn-dir", $d) }
$minerArgs += @(
    "--engine", $Stockfish, "--coach-prefix", "coach", "--coach-prefix", "clocklead-",
    "--quick-nodes", "$QuickNodes", "--deep-nodes", "$DeepNodes", "--jobs", "$Jobs", "--hash", "64",
    "--csv", (Join-Path $Out "turning-points.csv"), "--epd", (Join-Path $Out "turning-points.epd"),
    "--summary", (Join-Path $Out "summary.txt"))
Write-Host "Output: $Out" -ForegroundColor Cyan
& $miner @minerArgs
if ($LASTEXITCODE -ne 0) { throw "loss_miner stopped with an error (exit code $LASTEXITCODE)." }
Write-Host ""
Write-Host "Done. Summary: $(Join-Path $Out 'summary.txt')" -ForegroundColor Green
