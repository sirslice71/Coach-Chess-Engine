param(
    [Parameter(Mandatory=$true)][double]$LabelScale,
    [string]$Data="G:\nnue-data",
    [string]$Source="",
    [string]$Out=""
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'datagen_helpers.ps1')
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
if(-not $Source){$Source=Find-LatestDatagenDataset $Data -CompleteOnly}
if(-not $Out){$Out=Join-Path $Data ('relabelled/run-'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))}
$scale=$LabelScale.ToString([Globalization.CultureInfo]::InvariantCulture)
Push-Location $repo
try{
    python coach4/datagen/relabel_schema3.py --source $Source --out $Out --label-scale $scale
    if($LASTEXITCODE -ne 0){throw 'Offline relabel failed; original dataset was not rewritten'}
}finally{Pop-Location}
