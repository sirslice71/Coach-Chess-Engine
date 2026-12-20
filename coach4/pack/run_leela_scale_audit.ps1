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
    cargo build --manifest-path coach3/Cargo.toml --release --locked --features coach4-datagen --bin coach4-datagen
    if($LASTEXITCODE -ne 0){throw 'Datagen audit bridge build failed'}
    $argsList=@('--leela-scale-audit',$Binpack,'--positions',"$Positions",'--audit-workers',"$Workers")
    if($Stockfish){$argsList+=@('--stockfish',$Stockfish)}
    if($Out){$argsList+=@('--audit-out',$Out)}
    & ./coach3/target/release/coach4-datagen.exe @argsList
    if($LASTEXITCODE -ne 0){throw 'Leela scale audit failed; no training dataset was changed'}
}finally{Pop-Location}
