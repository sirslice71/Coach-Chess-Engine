param([switch]$Train,[switch]$Match,[switch]$SirApproved,[double]$SelfplayShare=0.10)
$ErrorActionPreference='Stop'
if($Train -eq $Match){throw 'Choose -Train or -Match'}
if($Match -and -not $SirApproved){throw 'HOLD MATCHES: Sir must approve; pass -SirApproved only after that'}
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$data='G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack'
$selfplay='G:\nnue-data\selfplay-relabel\run-20261220-003515-438-leela-v2-raw400\positions-00.txt'
$out='G:\nnue-data\mix-test-checkpoints'
$id='coach4-q1536-leela90-self10-v2'
if($SelfplayShare -ne 0.10){$id='coach4-q1536-self'+$SelfplayShare.ToString('0.######',[Globalization.CultureInfo]::InvariantCulture)+'-v2'}
if(-not [double]::IsNaN($SelfplayShare) -and $SelfplayShare -gt 0 -and $SelfplayShare -lt 1){}else{throw 'SelfplayShare must be between 0 and 1'}
Push-Location $repo
try{
 if($Train){
  if(-not $SirApproved){throw 'HOLD TRAINING: Sir must approve; pass -SirApproved only after that'}
  if(Test-Path (Join-Path $out ($id+'-mix.json'))){throw 'This mixed test already exists; refusing to overwrite it'}
  if(-not (Test-Path $data) -or -not (Test-Path $selfplay)){throw 'Leela data or completed relabelled selfplay is missing'}
  $env:COACH_DATAGEN_COMMIT=(& git rev-parse HEAD).Trim()
  & cargo build --release --locked --features cuda --manifest-path coach4/trainer/Cargo.toml
  if($LASTEXITCODE -ne 0){throw 'CUDA trainer build failed'}
  $share=$SelfplayShare.ToString([Globalization.CultureInfo]::InvariantCulture)
  & ./coach4/trainer/target/release/coach4-trainer.exe train $data --selfplay $selfplay --selfplay-share $share --sir-approved --id $id --hidden 1536 --qb 128 --l1-clip 0.99 --superbatches 80 --wdl 0.3 --lr 0.001 --threads 6 --out $out
  if($LASTEXITCODE -ne 0){throw 'Mixed test trainer failed'}
 }else{
  $new=Join-Path $out ($id+'-80\quantised.bin')
  if(-not (Test-Path $new)){throw "Test net not trained yet: $new"}
  $bestFile='G:\coach4\coach4\pack\BEST_NET.txt'
  $best=(Get-Content $bestFile|Where-Object {$_ -and -not $_.StartsWith('#')}|Select-Object -First 1).Trim().Trim('"')
  if(-not [IO.Path]::IsPathRooted($best)){$best=Join-Path (Split-Path $bestFile) $best}
  if(-not (Test-Path $best)){throw "Current BEST_NET target is missing: $best"}
  & (Join-Path $PSScriptRoot 'run_net_vs_net.ps1') -New $new -Old $best -TC '8+0.1' -Pairs 2000 -Concurrency 18 -Book 'G:\nnue-data\8moves_v3.pgn' -NoPromote
  if($LASTEXITCODE -ne 0){throw 'Net-vs-best pack failed'}
 }
}finally{Pop-Location}
