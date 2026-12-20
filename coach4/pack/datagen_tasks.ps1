param(
    [ValidateSet('CopyBook','TrainLatest')][string]$Task,
    [string]$Repo="",
    [string]$Data="G:\nnue-data",
    [string]$BestNet="G:\coach4\coach4\pack\BEST_NET.txt",
    [string]$Book=""
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'datagen_helpers.ps1')
if(-not $Repo){$Repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))}
if($Task -eq 'CopyBook'){
    Write-Host ('Opening book: '+(Copy-DatagenBook $Book $Data $Repo $BestNet))
    exit 0
}
$run=Find-LatestDatagenDataset $Data -CompleteOnly
$files=@(Get-ChildItem -LiteralPath $run -Filter 'positions-*.txt' -File | Where-Object Length -gt 0 | Sort-Object Name)
if(-not $files.Count){throw 'No training positions in latest completed dataset'}
Push-Location (Join-Path $Repo 'coach4/trainer')
try{
    cargo build --release --locked --features cuda
    if($LASTEXITCODE -ne 0){throw 'CUDA trainer build failed'}
    $exe=Join-Path $PWD 'target/release/coach4-trainer.exe'
    if($env:CARGO_TARGET_DIR){
        $target=$env:CARGO_TARGET_DIR
        if(-not [IO.Path]::IsPathRooted($target)){$target=Join-Path $PWD $target}
        $exe=Join-Path $target 'release/coach4-trainer.exe'
    }
    & $exe train ($files.FullName -join '+') --text --id coach4-selfplay --superbatches 40 --threads 6 --out (Join-Path $Data 'checkpoints') --hidden 512 --qb 128 --l1-clip 0.99
    if($LASTEXITCODE -ne 0){throw 'Trainer failed'}
}finally{Pop-Location}
