param(
    [switch]$SirApproved,
    [string]$SelfplayFiles='',
    [string]$SelfplayRoot='G:\nnue-data\selfplay-relabel',
    [string]$Out='G:\nnue-data\finetune-tests',
    [string]$Checkpoint='G:\nnue-data\checkpoints-night\q1536-2m-sb160-160',
    [string]$LeelaData='G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack+G:\nnue-data\test80-2024-02-feb-2tb7p.min-v2.v6.binpack'
)
$ErrorActionPreference='Stop'
if(-not $SirApproved){throw 'HOLD TRAINING: Sir must explicitly approve; no build or training started'}
. (Join-Path $PSScriptRoot 'finetune_helpers.ps1')
Wait-FinetuneIdle
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$data=Get-FinetuneLeelaData $LeelaData
Assert-FinetuneCheckpointBest $Checkpoint 'G:\coach4\coach4\pack\BEST_NET.txt'
$files=@(Get-FinetuneSources $SelfplayFiles $SelfplayRoot)
if($files -match '\+'){throw 'Selfplay file names cannot contain +'}
foreach($id in @('ft-q1536-2m-self3-v2','ft-q1536-2m-self0-v2')){
    if((Test-Path -LiteralPath (Join-Path $Out ($id+'-training.json'))) -or (Test-Path -LiteralPath (Join-Path $Out ($id+'-8')))){
        throw "Fine-tune id already exists; refusing to overwrite: $id"
    }
}
Push-Location $repo
try {
    foreach($file in $files) {
        & python coach4/datagen/check_run.py (Split-Path -Parent $file)
        if($LASTEXITCODE -ne 0){throw "Selfplay gate failed: $file"}
    }
    $env:COACH_DATAGEN_COMMIT=(& git rev-parse HEAD).Trim()
    Wait-FinetuneIdle
    $data=Get-FinetuneLeelaData $LeelaData
    Assert-FinetuneCheckpointBest $Checkpoint 'G:\coach4\coach4\pack\BEST_NET.txt'
    & cargo build --release --locked --features cuda --manifest-path coach4/trainer/Cargo.toml
    if($LASTEXITCODE -ne 0){throw 'CUDA trainer build failed'}
    $trainer=Join-Path $repo 'coach4/trainer/target/release/coach4-trainer.exe'
    foreach($id in @('ft-q1536-2m-self3-v2','ft-q1536-2m-self0-v2')) {
        Wait-FinetuneIdle
        $data=Get-FinetuneLeelaData $LeelaData
        Assert-FinetuneCheckpointBest $Checkpoint 'G:\coach4\coach4\pack\BEST_NET.txt'
        $opts=@('train',$data,'--init-from',$Checkpoint,'--sir-approved','--id',$id,'--hidden','1536','--qb','128',
            '--l1-clip','0.99','--superbatches','8','--lr','0.0001','--wdl','0.3','--threads','6','--seed','20261220','--out',$Out)
        if($id -eq 'ft-q1536-2m-self3-v2'){$opts+=@('--selfplay',($files -join '+'),'--selfplay-share','0.03')}
        Write-Host "Approved fine-tune: $id; weights-only; 8 superbatches; fresh cosine schedule"
        Write-Host 'Same starting weights, seed, threads and Leela buffer. Upstream Leela entropy/multithreaded shuffle is not reproducible; data order will NOT be identical.'
        & $trainer @opts
        if($LASTEXITCODE -ne 0){throw "Trainer failed: $id"}
    }
} finally {Pop-Location}
