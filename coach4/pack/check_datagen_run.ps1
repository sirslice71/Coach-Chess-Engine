param(
    [Parameter(Position=0)][string]$Run="",
    [switch]$Latest,
    [string]$Data="G:\nnue-data",
    [string]$Stockfish=""
)
$ErrorActionPreference='Stop'
$argsList=@((Join-Path $PSScriptRoot '../datagen/check_run.py'))
if($Run){$argsList+=$Run}
if($Latest){$argsList+='--latest'}
$argsList+=@('--data',$Data)
if($Stockfish){$argsList+=@('--stockfish',$Stockfish)}
& python @argsList
exit $LASTEXITCODE
