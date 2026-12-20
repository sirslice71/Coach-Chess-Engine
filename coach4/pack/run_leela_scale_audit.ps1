param(
    [string]$Binpack="G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack",
    [int]$Positions=2000,
    [string]$Stockfish="",
    [int]$Workers=4,
    [string]$Out=""
)
$ErrorActionPreference='Stop'
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
Push-Location $repo
try{
    python -m pip install --disable-pip-version-check --no-deps chess==1.11.2
    if($LASTEXITCODE -ne 0){throw 'python-chess installation failed'}
    $argsList=@('coach4/datagen/leela_scale_audit.py','--leela-scale-audit',$Binpack,'--positions',"$Positions",'--audit-workers',"$Workers")
    if($Stockfish){$argsList+=@('--stockfish',$Stockfish)}
    if($Out){$argsList+=@('--audit-out',$Out)}
    & python @argsList
    if($LASTEXITCODE -ne 0){throw 'Leela scale audit failed; no training dataset was changed'}
}finally{Pop-Location}
