param([string]$Source='',[string]$Data='G:\nnue-data')
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'datagen_helpers.ps1')
# Fine-tune pools use the V2 win-chance map (Sir, Dec 22), |raw| <= 400, mates excluded.
if(-not $Source){$source=Find-LatestDatagenDataset $Data -CompleteOnly}else{$source=$Source}
$out=Join-Path (Join-Path $Data 'selfplay-relabel') ((Split-Path -Leaf $source)+'-leela-v2-raw400')
if(Test-Path -LiteralPath $out){throw "Destination exists; never overwrite: $out"}
& (Join-Path $PSScriptRoot 'relabel_latest.ps1') -Data $Data -Source $source -Out $out -RawCpMap (Join-Path $PSScriptRoot '../datagen/maps/leela-raw-cp-v2.tsv') -UniformWeight -MaxAbsRaw 400
if($LASTEXITCODE -ne 0){throw 'Filtered relabel failed'}
