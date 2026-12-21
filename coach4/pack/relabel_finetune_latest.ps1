$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'datagen_helpers.ps1')
$source=Find-LatestDatagenDataset 'G:\nnue-data' -CompleteOnly
$out=Join-Path 'G:\nnue-data\selfplay-relabel' ((Split-Path -Leaf $source)+'-leela-v1-raw400')
if(Test-Path -LiteralPath $out){throw "Destination exists; never overwrite: $out"}
& (Join-Path $PSScriptRoot 'relabel_latest.ps1') -Source $source -Out $out -RawCpMap (Join-Path $PSScriptRoot '../datagen/maps/leela-raw-cp-v1.tsv') -UniformWeight -MaxAbsRaw 400
if($LASTEXITCODE -ne 0){throw 'Filtered relabel failed'}
