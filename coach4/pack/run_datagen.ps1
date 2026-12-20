param(
    [string]$Repo = "",
    [string]$BestNet = "G:\coach4\coach4\pack\BEST_NET.txt",
    [string]$Data = "G:\nnue-data",
    [string]$Stockfish = "",
    [string]$Book = "",
    [int]$Threads = 18,
    [int]$Games = 1000,
    [long]$Nodes = 5000,
    [long]$SfNodes = 50000,
    [switch]$WeightDisagreement,
    [int]$DisagreementCp = 200
)
$ErrorActionPreference = 'Stop'
function Find-File([string]$Given,[string]$Filter) {
    if($Given) { return (Resolve-Path -LiteralPath $Given -ErrorAction Stop).Path }
    foreach($root in @($Data,(Join-Path $env:USERPROFILE 'Downloads'),(Join-Path $Repo 'coach4\pack'))) {
        if(Test-Path -LiteralPath $root) {
            $hit=Get-ChildItem -LiteralPath $root -Filter $Filter -File -Recurse -ErrorAction SilentlyContinue |
                Sort-Object LastWriteTime -Descending | Select-Object -First 1
            if($hit){return $hit.FullName}
        }
    }
    throw "Cannot find $Filter. Supply -Stockfish / -Book with its full path."
}
if(-not $Repo){$Repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))}
$Repo=(Resolve-Path -LiteralPath $Repo).Path
if(-not (Test-Path -LiteralPath $BestNet)) {
    throw 'coach4\pack\BEST_NET.txt is missing. Set it to the current best quantised.bin path; no guessed net will be used.'
}
$Stockfish=Find-File $Stockfish '*stockfish*.exe'
$Book=Find-File $Book '8moves_v3.pgn'
if($Threads -lt 1 -or $Threads -gt 18){throw 'Use1..18 workers to leave2 hardware threads for Windows'}
New-Item -ItemType Directory -Path $Data -Force | Out-Null
$out=Join-Path $Data ('selfplay\run-'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
Push-Location $Repo
try {
    python -m pip install --disable-pip-version-check --no-deps chess==1.11.2
    if($LASTEXITCODE -ne 0){throw 'python-chess installation failed'}
    $env:COACH_DATAGEN_COMMIT=(& git rev-parse HEAD).Trim()
    if($LASTEXITCODE -ne 0){throw 'Cannot identify source commit'}
    Push-Location coach3
    try {
        cargo build --release --locked --features coach4-datagen --bin coach4-datagen
        if($LASTEXITCODE -ne 0){throw 'Datagen build failed'}
    } finally {Pop-Location}
    $exe=Join-Path $Repo 'coach3\target\release\coach4-datagen.exe'
    if($env:CARGO_TARGET_DIR) {
        $target=$env:CARGO_TARGET_DIR
        if(-not [IO.Path]::IsPathRooted($target)){$target=Join-Path (Join-Path $Repo 'coach3') $target}
        $exe=Join-Path $target 'release\coach4-datagen.exe'
    }
    if(-not(Test-Path -LiteralPath $exe)){throw "Built executable missing: $exe"}
    $argsList=@('--best-net',$BestNet,'--book',$Book,'--stockfish',$Stockfish,'--out',$out,
        '--threads',"$Threads",'--games',"$Games",'--nodes',"$Nodes",'--sf-nodes',"$SfNodes",
        '--hash','16','--disagreement-cp',"$DisagreementCp")
    if($WeightDisagreement){$argsList+='--weight-disagreement'}
    Write-Host "Book: $Book; teacher: $Stockfish; output: $out"
    & $exe @argsList
    if($LASTEXITCODE -ne 0){throw "Datagen failed; keep INCOMPLETE output for diagnosis: $out"}
    Write-Host "Complete: $out"
} finally {Pop-Location}
