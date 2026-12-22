param([switch]$SirApproved,[string]$Out='G:\nnue-data\finetune-tests',[int]$Concurrency=18)
$ErrorActionPreference='Stop'
if(-not $SirApproved){throw 'HOLD MATCHES: Sir must explicitly approve; no build or matches started'}
. (Join-Path $PSScriptRoot 'finetune_helpers.ps1')
Wait-FinetuneIdle
$bestFile='G:\coach4\coach4\pack\BEST_NET.txt'
$best=(Get-Content -LiteralPath $bestFile | Where-Object {$_ -and -not $_.StartsWith('#')} | Select-Object -First 1).Trim().Trim('"')
if(-not [IO.Path]::IsPathRooted($best)){$best=Join-Path (Split-Path $bestFile) $best}
if(-not (Test-Path -LiteralPath $best)){throw "BEST_NET target missing: $best"}
# Freeze the opponent for both tests; never promote or rewrite BEST_NET.
$bestSha=(Get-FileHash -Algorithm SHA256 -LiteralPath $best).Hash.ToLower()
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$snapshot=Join-Path $Out ("best-"+$bestSha+".bin")
if(-not (Test-Path -LiteralPath $snapshot)){Copy-Item -LiteralPath $best -Destination $snapshot}
if((Get-FileHash -Algorithm SHA256 -LiteralPath $snapshot).Hash.ToLower() -ne $bestSha){throw 'Best snapshot SHA mismatch'}
$ids=@('ft-q1536-2m-self3-v2','ft-q1536-2m-self0-v2')
foreach($id in $ids){if(-not (Test-Path -LiteralPath (Join-Path $Out ($id+'-8\quantised.bin')))){throw "Fine-tuned checkpoint missing: $id"}}
$results=@()
foreach($id in $ids) {
    Wait-FinetuneIdle
    $net=Join-Path $Out ($id+'-8\quantised.bin')
    $sha=(Get-FileHash -Algorithm SHA256 -LiteralPath $net).Hash.ToLower()
    $tag="finetune_$($id)_$($sha.Substring(0,8))_vs_$($bestSha.Substring(0,8))"
    & (Join-Path $PSScriptRoot 'run_net_vs_net.ps1') -New $net -Old $snapshot -TC '8+0.1' -Pairs 2000 -Concurrency $Concurrency -Book 'G:\nnue-data\8moves_v3.pgn' -NoPromote -Tag $tag -Unattended
    if($LASTEXITCODE -ne 0){throw "Fine-tune pack failed: $id"}
    $folder=Join-Path $PSScriptRoot ("matches\"+$tag+"_8p01")
    $results+=Read-FinetuneResult $folder
    & (Join-Path $PSScriptRoot 'elo_history.ps1') -FromMatch $folder -Quiet -Note 'fine-tune test; no promotion; common frozen BEST_NET'
}
$delta=Compare-FinetuneResults $results[0] $results[1]
$lines=@('Fine-tune test (8+0.1, up to 2000 pairs each, existing normalized-Elo SPRT; NoPromote)',
    "Frozen BEST_NET SHA-256: $bestSha",($results | Format-Table Net,Games,Score,Elo,Error,Verdict,Problems -AutoSize | Out-String),
    ('Test minus control Elo: {0:F2} +/- {1:F2}' -f $delta.Delta,$delta.Error),$delta.Method,'BEST_NET unchanged by these scripts; no automatic keep/drop decision.')
$lines | Set-Content -LiteralPath (Join-Path $Out 'FINETUNE-MATCH-SUMMARY.txt')
$lines | ForEach-Object {Write-Host $_}
