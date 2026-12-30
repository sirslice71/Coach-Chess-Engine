<#
Overnight fine-tune of whatever net is the best when it starts (Sir, Dec 22).

1. Waits until nothing else has run for 3 minutes in a row (matches, training,
   self-play, relabels, label checks), so training never shares the PC.
2. Stops if the data drive has less than -MinFreeGB free.
3. Reads BEST_NET.txt next to this script and finds that net's checkpoint
   folder by SHA-256 under <Data>\finetune-tests and <Data>\checkpoints-night.
   The width comes from raw.bin. If the folder has no shape.json (nets trained
   on coach4/nnue write none), make_shape_json.ps1 from the datagen worktree
   writes and verifies one (QB 128, clip 0.99).
4. Fine-tunes it with the recipe that worked on Dec 22: LR 1e-5 cosine, fresh
   Adam, 8 superbatches, WDL 0.3, Jan+Feb Leela data plus every finished V2
   raw400 self-play pool at -Share (default 0.06; 0.03 gave +12.1).
5. Plays the result against the best net at 8+0.1 with -AutoPromote: a pass,
   or a soft pass at the 4,000-game cap with LLR 1 or more, becomes the best
   net. run_pack logs the match with its Elo figures in ELO-HISTORY.
Nothing is overwritten: a run id that exists is refused.

Run:
  powershell -NoProfile -ExecutionPolicy Bypass -File .\night_finetune.ps1
Options: -FromCheckpoint <folder>  (fine-tune this checkpoint instead of the
           best net's, for example a new width; the match is still against the
           best; -Checkpoint is accepted as another name for it)
         -Share 0.06  -Superbatches 8  -Lr 0.00001  -Seed 20261223  -TC 8+0.1
         -Data G:\nnue-data  -Datagen G:\coach4-datagen  -MinFreeGB 3
Unknown options stop the script before it does anything (until Dec 26 the
parameter was declared as -Checkpoint while the script read -FromCheckpoint,
so -FromCheckpoint was silently ignored and the best net was fine-tuned).
#>
[CmdletBinding()]
param(
    [switch]$TrainOnly,
    [string]$ResumeDir,
    [int]$StartBatch = 1,
    [int]$SaveRate = 10,
    [string]$RunId,
    [string]$BestNetFile,
    [string]$Pool,
    [switch]$Lc0,
    [switch]$ScoreOnly,
    [switch]$BuildTrainer,
    [Alias("Checkpoint")][string]$FromCheckpoint = "",
    [string]$Data = "G:\nnue-data",
    [string]$Datagen = "G:\coach4-datagen",
    [double]$Share = 0.06,
    [int]$Superbatches = 8,
    [string]$Lr = "0.00001",
    [int]$Seed = 20261223,
    [string]$TC = "8+0.1",
    [double]$MinFreeGB = 3
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$inv = [Globalization.CultureInfo]::InvariantCulture
. (Join-Path $Datagen "coach4\pack\finetune_helpers.ps1")

function Wait-Idle {
    $pattern = 'deep_rescore|net_drift|label_conflicts|run_finetune|relabel|run_datagen|run_search_option|run_(pack|nnue_pack|net_vs_net|calibration|tune_check|search_tune|loss_mining|history|mix_test|clocklead)|overnight\.ps1|make_shape_json'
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

Write-Host "Waiting until nothing else has run for 3 minutes in a row ..." -ForegroundColor Cyan
if (-not $TrainOnly) { Wait-Idle }
Write-Host ("Starting at " + (Get-Date -Format "HH:mm")) -ForegroundColor Cyan

$drive = (Get-Item -LiteralPath $Data).PSDrive
$freeGB = [math]::Round($drive.Free / 1GB, 1)
if ($freeGB -lt $MinFreeGB) { throw "Only $freeGB GB free on $($drive.Name): (need $MinFreeGB GB); nothing trained." }
Write-Host "Free on $($drive.Name): $freeGB GB"

# The checkpoint to fine-tune: -FromCheckpoint, or the best net's, found by SHA-256.
if ($FromCheckpoint) {
    $checkpoint = (Resolve-Path -LiteralPath $FromCheckpoint).Path
    $startSha = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $checkpoint "quantised.bin")).Hash.ToLower()
    Write-Host "Fine-tuning the given checkpoint $checkpoint (SHA-256 $startSha); the match is against the best net."
} else {
    if (-not $BestNetFile) { $BestNetFile = Join-Path $here "BEST_NET.txt" }
    $best = (Get-Content -LiteralPath $BestNetFile -TotalCount 1).Trim().Trim('"')
    if (-not [IO.Path]::IsPathRooted($best)) { $best = Join-Path (Split-Path $BestNetFile) $best }
    $bestSha = (Get-FileHash -Algorithm SHA256 -LiteralPath $best).Hash.ToLower()
    Write-Host "Best net: $best (SHA-256 $bestSha)"
    $checkpoint = $null
    foreach ($root in @((Join-Path $Data "finetune-tests"), (Join-Path $Data "checkpoints-night"))) {
        if (-not (Test-Path -LiteralPath $root)) { continue }
        $size = (Get-Item -LiteralPath $best).Length
        foreach ($q in Get-ChildItem -LiteralPath $root -Filter quantised.bin -Recurse -File -ErrorAction SilentlyContinue | Where-Object { $_.Length -eq $size }) {
            if ((Get-FileHash -Algorithm SHA256 -LiteralPath $q.FullName).Hash.ToLower() -eq $bestSha) { $checkpoint = $q.DirectoryName; break }
        }
        if ($checkpoint) { break }
    }
    if (-not $checkpoint) { throw "No checkpoint folder holds the best net (SHA-256 $bestSha); nothing trained." }
    $startSha = $bestSha
}
$rawLength = (Get-Item -LiteralPath (Join-Path $checkpoint "raw.bin")).Length
$width = [int](($rawLength / 4 - 1) / 771)
if ((771 * [long]$width + 1) * 4 -ne $rawLength) { throw "raw.bin in $checkpoint does not fit a (768 -> H)x2 -> 1 net" }
Write-Host "Checkpoint: $checkpoint (width $width)"
if (-not (Test-Path -LiteralPath (Join-Path $checkpoint "shape.json"))) {
    Write-Host "Writing and verifying shape.json for this checkpoint ..." -ForegroundColor Cyan
    & (Join-Path $Datagen "coach4\pack\make_shape_json.ps1") -Checkpoint $checkpoint -Width $width -QB 128 -Clip 0.99
    if (-not (Test-Path -LiteralPath (Join-Path $checkpoint "shape.json"))) { throw "shape.json was not written; nothing trained." }
}

$id = "ft-" + $startSha.Substring(0, 8) + "-self" + [int][math]::Round($Share * 100) + "-v2-lr1e5"
if ($RunId) { $id = $RunId }
$out = Join-Path $Data "finetune-tests"
if ((-not $ResumeDir -and (Test-Path -LiteralPath (Join-Path $out "$id-training.json"))) -or (Test-Path -LiteralPath (Join-Path $out "$id-$Superbatches"))) {
    throw "Run $id already exists; refusing to overwrite."
}
$leela = Get-FinetuneLeelaData ((Join-Path $Data "test80-2024-01-jan-2tb7p.min-v2.v6.binpack") + "+" + (Join-Path $Data "test80-2024-02-feb-2tb7p.min-v2.v6.binpack"))
$pools = @()
if ($Share -gt 0) {
    $poolRoot = if ($Lc0) { "selfplay-lc0" } else { "selfplay-relabel" }
    $pools = @(Get-FinetuneSources $Pool (Join-Path $Data $poolRoot) -Lc0:$Lc0)
}
if ($BuildTrainer) {
    & cargo build --release --locked --features cuda --manifest-path (Join-Path $Datagen 'coach4/trainer/Cargo.toml')
    if ($LASTEXITCODE) { throw 'CUDA trainer build failed' }
}
$trainer = Join-Path $Datagen "coach4\trainer\target\release\coach4-trainer.exe"
if (-not (Test-Path -LiteralPath $trainer)) { throw "CUDA trainer not built: $trainer" }

Push-Location $Datagen
try {
    foreach ($file in $pools) {
        if ($Lc0) { & python -B coach4/lc0/pools.py (Split-Path -Parent $file) }
        else { & python coach4/datagen/check_run.py (Split-Path -Parent $file) }
        if ($LASTEXITCODE -ne 0) { throw "Self-play gate failed: $file" }
    }
    $env:COACH_DATAGEN_COMMIT = (& git rev-parse HEAD).Trim()
    $shareText = $Share.ToString($inv)
    Write-Host "Training $id : width $width, LR $Lr, $Superbatches superbatches, self-play share $Share" -ForegroundColor Cyan
    $extra = @('--save-rate',"$SaveRate")
    if ($ResumeDir) { $extra += @('--resume',$ResumeDir,'--start',"$StartBatch") }
    else { $extra += @('--init-from',$checkpoint) }
    if ($Share -gt 0) { $extra += @('--selfplay',($pools -join '+'),'--selfplay-share',$shareText) }
    if ($ScoreOnly) { $extra += '--selfplay-score-only' }
    & $trainer train $leela @extra --sir-approved --id $id --hidden "$width" --qb 128 --l1-clip 0.99 `
        --superbatches "$Superbatches" --lr $Lr --wdl 0.3 --threads 6 --seed "$Seed" --out $out
    if ($LASTEXITCODE -ne 0) { throw "Training failed: $id" }
} finally { Pop-Location }
$new = Join-Path $out "$id-$Superbatches\quantised.bin"
if (-not (Test-Path -LiteralPath $new)) { throw "Trained net missing: $new" }
Write-Host ("Training done at " + (Get-Date -Format "HH:mm")) -ForegroundColor Cyan

if ($TrainOnly) { return }
Write-Host "Playing $id against the best net at $TC (a pass or soft pass becomes the best net) ..." -ForegroundColor Cyan
& (Join-Path $here "run_net_vs_net.ps1") -New $new -TC $TC -AutoPromote
Write-Host ("Finished at " + (Get-Date -Format "HH:mm")) -ForegroundColor Cyan
