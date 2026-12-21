param(
    [double]$LabelScale=1,
    [double]$RawCpScale=1,
    [string]$RawCpMap="",
    [int]$LabelCap=2500,
    [switch]$UniformWeight,
    [int]$MaxAbsRaw=-1,
    [string]$Data="G:\nnue-data",
    [string]$Source="",
    [string]$Out=""
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'datagen_helpers.ps1')
$choices=@('LabelScale','RawCpScale','RawCpMap').Where({$PSBoundParameters.ContainsKey($_)})
if($choices.Count -ne 1){throw 'Choose exactly one of -LabelScale, -RawCpScale or -RawCpMap; no transform is applied by default'}
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
if(-not $Source){$Source=Find-LatestDatagenDataset $Data -CompleteOnly}
if(-not $Out){$Out=Join-Path $Data ('relabelled/run-'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))}
$argsList=@('coach4/datagen/relabel_schema3.py','--source',$Source,'--out',$Out)
switch($choices[0]){
    'LabelScale' {$argsList+=@('--label-scale',$LabelScale.ToString([Globalization.CultureInfo]::InvariantCulture))}
    'RawCpScale' {$argsList+=@('--raw-cp-scale',$RawCpScale.ToString([Globalization.CultureInfo]::InvariantCulture))}
    'RawCpMap' {$argsList+=@('--raw-cp-map',$RawCpMap)}
}
if($choices[0] -ne 'LabelScale' -or $PSBoundParameters.ContainsKey('LabelCap')){$argsList+=@('--label-cap',"$LabelCap")}
if($UniformWeight){$argsList+='--uniform-weight'}
if($PSBoundParameters.ContainsKey('MaxAbsRaw')){$argsList+=@('--max-abs-raw',"$MaxAbsRaw")}
Push-Location $repo
try{
    & python @argsList
    if($LASTEXITCODE -ne 0){throw 'Offline relabel failed; original dataset was not rewritten'}
}finally{Pop-Location}
