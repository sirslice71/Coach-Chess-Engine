<#
Relabels every finished self-play night under <Data>\selfplay with the V2
win-chance map (Sir, Dec 22), keeping |raw Stockfish cp| <= 400 and dropping
mates, into <Data>\selfplay-relabel\<run>-leela-v2-raw400. A night that already
has a finished V2 pool is reported, not redone; an unfinished one is refused,
never overwritten. Prints rows kept per pool and the total.
No Stockfish, no training, no matches.
#>
param([string]$Data='G:\nnue-data',[string]$OnlyRun='')
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'datagen_helpers.ps1')
. (Join-Path $PSScriptRoot 'finetune_helpers.ps1')
$map=Join-Path $PSScriptRoot '../datagen/maps/leela-raw-cp-v2.tsv'
$sources=@(Get-CompleteDatagenDatasets $Data)
if($OnlyRun){$sources=@($sources | Where-Object {(Split-Path -Leaf $_) -eq $OnlyRun})}
if(-not $sources.Count){throw "No finished self-play nights under $(Join-Path $Data 'selfplay')"}
$rows=@()
foreach($source in $sources){
    $name=Split-Path -Leaf $source
    $out=Join-Path (Join-Path $Data 'selfplay-relabel') ($name+'-leela-v2-raw400')
    $done=(Test-Path -LiteralPath (Join-Path $out 'COMPLETE')) -and -not (Test-Path -LiteralPath (Join-Path $out 'INCOMPLETE'))
    if(Test-Path -LiteralPath $out){
        if(-not $done){throw "An unfinished V2 pool is in the way; it is never overwritten. Move it aside, then run again: $out"}
        $transform=(Get-Content -Raw -LiteralPath (Join-Path $out 'metadata.json') | ConvertFrom-Json).label_transform
        if(-not (Test-FinetuneV2Map $transform)){
            if(Test-FinetuneV1Map $transform){throw "Found a V1 map in a V2 pool. Move it aside and relabel with V2: $out"}
            throw "The existing pool does not match the V2 map. Check its metadata: $out"
        }
        Write-Host "Already relabelled with V2: $name"
    }else{
        Write-Host "Relabelling with V2: $name"
        & (Join-Path $PSScriptRoot 'relabel_latest.ps1') -Data $Data -Source $source -Out $out -RawCpMap $map -UniformWeight -MaxAbsRaw 400
        if($LASTEXITCODE -ne 0){throw "Relabel failed: $name"}
    }
    $filter=(Get-Content -Raw -LiteralPath (Join-Path $out 'metadata.json') | ConvertFrom-Json).row_filter
    $rows+=[pscustomobject]@{Pool=($name+'-leela-v2-raw400');Kept=[long]$filter.rows_kept;Dropped=[long]$filter.rows_dropped;Mates=[long]$filter.mates_dropped}
}
$rows | Format-Table Pool,Kept,Dropped,Mates -AutoSize | Out-String | Write-Host
Write-Host ("Total rows kept: {0:N0} in {1} V2 pools. No training or matches were started." -f ($rows | Measure-Object Kept -Sum).Sum,$rows.Count)
