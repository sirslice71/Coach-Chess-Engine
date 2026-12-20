$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../pack/datagen_helpers.ps1')
function Check($Condition,[string]$Message){if(-not $Condition){throw $Message}}
function Reject([scriptblock]$Action){$failed=$false;try{& $Action | Out-Null}catch{$failed=$true};Check $failed 'Expected refusal'}
Check ((@(Get-DatagenWeightArgs $true $false 200 $false $false $false) -join ' ') -eq '--weight-disagreement --disagreement-cp 200') 'Default weighting'
Check ((@(Get-DatagenWeightArgs $true $true 200 $false $false $false) -join ' ') -eq '--no-weight --disagreement-cp 200') 'NoWeight'
Check (@(Get-DatagenWeightArgs $true $false 200 $true $false $false).Count -eq 0) 'Resume must inherit saved policy'
Check ((@(Get-DatagenWeightArgs $false $false 200 $true $true $false) -join ' ') -eq '--no-weight') 'Explicit disabled weight'
Reject {Get-DatagenWeightArgs $true $true 200 $false $true $false}
Reject {Get-DatagenWeightArgs $true $false 0 $false $false $false}
Check ($null -eq (Select-DatagenTeacher @())) 'Empty teacher list'
$one=[pscustomobject]@{FullName='one.exe'}
Check ((Select-DatagenTeacher @($one)).FullName -eq 'one.exe') 'Single teacher'
Reject {Select-DatagenTeacher @($one,[pscustomobject]@{FullName='two.exe'})}
$root=Join-Path ([IO.Path]::GetTempPath()) ('coach-datagen-helpers-'+[guid]::NewGuid().ToString('N'))
try{
    $run=Join-Path $root 'selfplay/run-one'
    New-Item -ItemType Directory -Force -Path $run | Out-Null
    foreach($name in @('metadata.json','checkpoint.json','COMPLETE')){Set-Content -LiteralPath (Join-Path $run $name) -Value '{}'}
    Check ((Find-LatestDatagenDataset $root -CompleteOnly) -eq $run) 'Latest complete dataset'
    Set-Content -LiteralPath (Join-Path $run 'INCOMPLETE') -Value ''
    Reject {Find-LatestDatagenDataset $root -CompleteOnly}
    Check ((Find-LatestDatagenDataset $root) -eq $run) 'Incomplete checkpoint can resume'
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
