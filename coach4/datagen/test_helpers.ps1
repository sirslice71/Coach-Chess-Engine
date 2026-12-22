$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../pack/datagen_helpers.ps1')
function Check($Condition,[string]$Message){if(-not $Condition){throw $Message}}
function Reject([scriptblock]$Action){$failed=$false;try{& $Action | Out-Null}catch{$failed=$true};Check $failed 'Expected refusal'}
Check ((@(Get-DatagenWeightArgs $true $false 10 $false $false $false) -join ' ') -eq '--weight-disagreement --disagreement-wdl 10') 'Default weighting'
Check ((@(Get-DatagenWeightArgs $true $true 10 $false $false $false) -join ' ') -eq '--no-weight --disagreement-wdl 10') 'NoWeight'
Check (@(Get-DatagenWeightArgs $true $false 10 $true $false $false).Count -eq 0) 'Resume must inherit saved policy'
Check ((@(Get-DatagenWeightArgs $false $false 10 $true $true $false) -join ' ') -eq '--no-weight') 'Explicit disabled weight'
Reject {Get-DatagenWeightArgs $true $true 10 $false $true $false}
Reject {Get-DatagenWeightArgs $true $false -1 $false $false $false}
Check ($null -eq (Select-DatagenTeacher @())) 'Empty teacher list'
$one=[pscustomobject]@{FullName='one.exe'}
Check ((Select-DatagenTeacher @($one)).FullName -eq 'one.exe') 'Single teacher'
Reject {Select-DatagenTeacher @($one,[pscustomobject]@{FullName='two.exe'})}
$root=Join-Path ([IO.Path]::GetTempPath()) ('coach-datagen-helpers-'+[guid]::NewGuid().ToString('N'))
try{
    $run=Join-Path $root 'selfplay/run-one'
    New-Item -ItemType Directory -Force -Path $run | Out-Null
    foreach($name in @('metadata.json','checkpoint.json','COMPLETE')){Set-Content -LiteralPath (Join-Path $run $name) -Value '{"schema":3,"score_units":"wdl-logit-400-cap-1000-v1"}'}
    Set-Content -LiteralPath (Join-Path $run 'checkpoint.json') -Value '{"counts":{"games":3,"positions":12}}'
    $skeleton=Join-Path $root 'selfplay/newer-skeleton'
    New-Item -ItemType Directory -Force -Path $skeleton | Out-Null
    Set-Content -LiteralPath (Join-Path $skeleton 'metadata.json') -Value '{"schema":3,"score_units":"wdl-logit-400-cap-1000-v1"}'
    Set-Content -LiteralPath (Join-Path $skeleton 'checkpoint.json') -Value '{"counts":{"games":0,"positions":0}}'
    (Get-Item -LiteralPath $skeleton).LastWriteTime=(Get-Date).AddMinutes(1)
    $selection=@(Find-LatestDatagenDataset $root -CompleteOnly 6>&1)
    Check ($selection[-1] -eq $run) 'Latest complete dataset'
    Check (($selection | Out-String) -match 'games=3 positions=12') 'Selected counts printed'
    Check ((Find-LatestDatagenDataset $root) -eq $run) 'Skip newest zero-game skeleton'
    $all=@(Get-CompleteDatagenDatasets $root)
    Check ($all.Count -eq 1 -and $all[0] -eq $run) 'All complete datasets: one night, skeleton skipped'
    Set-Content -LiteralPath (Join-Path $run 'INCOMPLETE') -Value ''
    Reject {Find-LatestDatagenDataset $root -CompleteOnly}
    Check ((Find-LatestDatagenDataset $root) -eq $run) 'Incomplete checkpoint can resume'
    Check (@(Get-CompleteDatagenDatasets $root).Count -eq 0) 'Incomplete night left out of relabel-all'
    $before=Get-DatagenFingerprint $run
    Check ((Get-DatagenFailureMessage $run $true $before $before $true $false) -match 'Resume was refused; dataset is unchanged') 'Refused complete resume diagnostic'
    Check ((Get-DatagenFailureMessage $run $true $before 'changed' $true $false) -notmatch 'unchanged') 'Changed complete data not called unchanged'
    Check ((Get-DatagenFailureMessage $run $true $before $before $false $true) -match 'INCOMPLETE output retained') 'Real incomplete error'
    Check ((Get-DatagenFailureMessage $run $false '' '' $false $false) -notmatch 'INCOMPLETE output retained') 'Missing output not called incomplete'
    Set-Content -LiteralPath (Join-Path $run 'metadata.json') -Value '{"changed":true}'
    Check ((Get-DatagenFingerprint $run) -ne $before) 'Fingerprint detects changed metadata'
    $source=Join-Path $root 'source.pgn';Set-Content -LiteralPath $source -Value 'original'
    $target=Copy-DatagenBook $source $root $root (Join-Path $root 'BEST_NET.txt')
    Check ((Get-Content -LiteralPath $target -Raw).Trim() -eq 'original') 'Book copy'
    Set-Content -LiteralPath $source -Value 'changed'
    Copy-DatagenBook $source $root $root (Join-Path $root 'BEST_NET.txt') | Out-Null
    Check ((Get-Content -LiteralPath $target -Raw).Trim() -eq 'original') 'Never overwrite existing book'
}finally{
    # This GUID-named directory is created and owned by this test.
    if(Test-Path -LiteralPath $root){Remove-Item -LiteralPath $root -Recurse -Force}
}
Write-Host 'Datagen launcher helper checks passed'
