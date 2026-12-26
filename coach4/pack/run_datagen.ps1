param(
    [string]$OutputRun = "",
    [string]$Repo = "",
    [string]$BestNet = "G:\coach4\coach4\pack\BEST_NET.txt",
    [string]$Data = "G:\nnue-data",
    [string]$Stockfish = "",
    [ValidateSet(19)][int]$StockfishVersion = 19,
    [string]$Book = "",
    [int]$Threads = 18,
    [long]$Games = 0,
    [double]$Minutes = 0,
    [long]$MaxPositions = 0,
    [double]$Bench = 0,
    [string]$Resume = "",
    [switch]$ResumeLatest,
    [string]$Pgn = "",
    [long]$Nodes = 0,
    [long]$SfNodes = 0,
    [switch]$WeightDisagreement = $true,
    [switch]$NoWeight,
    [int]$DisagreementWdl = 10,
    [double]$LabelScale = 1
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'datagen_helpers.ps1')
function Get-Teacher {
    if($Stockfish){return (Resolve-Path -LiteralPath $Stockfish).Path}
    $cache=Join-Path $Data ("stockfish-"+$StockfishVersion)
    New-Item -ItemType Directory -Force -Path $cache | Out-Null
    $hit=Select-DatagenTeacher @(Get-ChildItem -LiteralPath $cache -Filter '*stockfish*.exe' -File -Recurse)
    if(-not $hit){
        $release=Invoke-RestMethod -Uri "https://api.github.com/repos/official-stockfish/Stockfish/releases/tags/sf_$StockfishVersion" -Headers @{ 'User-Agent'='Coach-datagen' }
        $asset=$release.assets | Where-Object name -eq 'stockfish-windows-x86-64-avx2.zip' | Select-Object -First 1
        if(-not $asset){
            $asset=$release.assets | Where-Object name -eq 'stockfish-windows-x86-64-universal.zip' | Select-Object -First 1
            Write-Host 'Stockfish 19 ships universal x86-64 binaries, not a separate AVX2 ZIP; the official binary selects optimal CPU code automatically.'
        }
        if(-not $asset -or $asset.browser_download_url -notlike 'https://github.com/official-stockfish/Stockfish/releases/download/sf_19/*'){
            throw 'Official Stockfish 19 Windows x86-64 release asset missing'
        }
        $archive=Join-Path $cache $asset.name
        Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $archive -UseBasicParsing
        $zipSha=(Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
        if(-not $asset.digest -or $asset.digest -ne ("sha256:"+$zipSha)){throw 'Stockfish archive SHA-256 differs from official release digest'}
        Expand-Archive -LiteralPath $archive -DestinationPath $cache -Force
        $hit=Select-DatagenTeacher @(Get-ChildItem -LiteralPath $cache -Filter '*stockfish*.exe' -File -Recurse)
    }
    if(-not $hit){throw 'No Stockfish executable in official release archive'}
    return $hit.FullName
}
if(-not $Repo){$Repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))}
$Repo=(Resolve-Path -LiteralPath $Repo).Path
if(-not(Test-Path -LiteralPath $BestNet)){throw 'BEST_NET.txt missing; no guessed net will be used'}
if($Threads -lt 1 -or $Threads -gt 18){throw 'Use 1..18 workers to leave 2 hardware threads for Windows'}
if($Minutes -lt 0 -or $MaxPositions -lt 0 -or $Bench -lt 0 -or $Games -lt 0){throw 'Limits must be non-negative'}
if($Minutes -gt 0 -and $Bench -gt 0){throw 'Choose -Minutes or -Bench'}
if($ResumeLatest -and $Resume){throw 'Choose -ResumeLatest or -Resume'}
if($ResumeLatest){$Resume=Find-LatestDatagenDataset $Data}
$weightArgs=@(Get-DatagenWeightArgs $WeightDisagreement.IsPresent $NoWeight.IsPresent $DisagreementWdl ([bool]$Resume) ($PSBoundParameters.ContainsKey('WeightDisagreement')) ($PSBoundParameters.ContainsKey('DisagreementWdl')))
New-Item -ItemType Directory -Force -Path $Data | Out-Null
$Stockfish=Get-Teacher
$identity=@('uci','quit') | & $Stockfish
if($LASTEXITCODE -ne 0){throw 'Stockfish UCI preflight failed'}
$name=$identity | Where-Object {$_ -match '^id name Stockfish 19(?:$| )'} | Select-Object -First 1
if(-not $name){throw ('Teacher must report id name Stockfish 19. Got: '+(($identity | Where-Object {$_ -like 'id name *'}) -join ', '))}
Write-Host $name
Write-Host ('Stockfish EXE SHA-256: '+(Get-FileHash -LiteralPath $Stockfish -Algorithm SHA256).Hash.ToLowerInvariant())
if($Resume){
    $out=(Resolve-Path -LiteralPath $Resume).Path
    if(-not $Book){$Book=Join-Path $out 'book.snapshot.uci'}
}elseif($OutputRun){$out=$OutputRun}else{$out=Join-Path $Data ('selfplay\run-'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))}
$Book=Find-DatagenBook $Book $Data $Repo $BestNet
if(-not $Pgn){$Pgn=Join-Path $Data 'selfplay\coach-selfplay.pgn'}
Push-Location $Repo
try {
    if($Pgn -or [IO.Path]::GetExtension($Book) -eq '.pgn'){
        python -m pip install --disable-pip-version-check --no-deps chess==1.11.2
        if($LASTEXITCODE -ne 0){throw 'python-chess installation failed'}
    }
    $env:COACH_DATAGEN_COMMIT=(& git rev-parse HEAD).Trim()
    if($LASTEXITCODE -ne 0){throw 'Cannot identify source commit'}
    Push-Location coach3
    try {
        cargo build --release --locked --features coach4-datagen --bin coach4-datagen
        if($LASTEXITCODE -ne 0){throw 'Datagen build failed'}
    }finally{Pop-Location}
    $exe=Join-Path $Repo 'coach3\target\release\coach4-datagen.exe'
    if($env:CARGO_TARGET_DIR){
        $target=$env:CARGO_TARGET_DIR
        if(-not [IO.Path]::IsPathRooted($target)){$target=Join-Path (Join-Path $Repo 'coach3') $target}
        $exe=Join-Path $target 'release\coach4-datagen.exe'
    }
    $argsList=@('--pgn',$Pgn,'--best-net',$BestNet,'--book',$Book,'--stockfish',$Stockfish,'--threads',"$Threads")
    if($Resume){$argsList+=@('--resume',$out)}else{$argsList+=@('--out',$out)}
    if($Games -gt 0){$argsList+=@('--games',"$Games")}
    $inv=[Globalization.CultureInfo]::InvariantCulture
    if($Minutes -gt 0){$argsList+=@('--minutes',$Minutes.ToString($inv))}
    if($Bench -gt 0){$argsList+=@('--bench',$Bench.ToString($inv))}
    if($MaxPositions -gt 0){$argsList+=@('--max-positions',"$MaxPositions")}
    if($Nodes -gt 0){$argsList+=@('--nodes',"$Nodes")}
    if($SfNodes -gt 0){$argsList+=@('--sf-nodes',"$SfNodes")}
    if(-not $Resume -or $PSBoundParameters.ContainsKey("LabelScale")){$argsList+=@("--label-scale",$LabelScale.ToString($inv))}
    $argsList+=$weightArgs
    Write-Host "Output: $out. Ctrl+C stops new games and drains current work."
    # Use Process directly, not PowerShell's native-command tracker (which can
    # terminate its native child on Ctrl+C). JSON avoids Windows argv quoting.
    $info=New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName=$exe;$info.UseShellExecute=$false;$info.WorkingDirectory=$Repo
    $info.EnvironmentVariables['COACH_DATAGEN_ARGS']=ConvertTo-Json -InputObject $argsList -Compress
    $beforeFingerprint=if($Resume){Get-DatagenFingerprint $out}else{""}
    $process=[System.Diagnostics.Process]::Start($info)
    try{$process.WaitForExit()}finally{
        if(-not $process.HasExited){Write-Host 'Waiting for datagen to finish in-flight games...';$process.WaitForExit()}
    }
    if($process.ExitCode -ne 0){
        $afterFingerprint=Get-DatagenFingerprint $out
        $message=Get-DatagenFailureMessage $out ([bool]$Resume) $beforeFingerprint $afterFingerprint (Test-Path -LiteralPath (Join-Path $out 'COMPLETE')) (Test-Path -LiteralPath (Join-Path $out 'INCOMPLETE'))
        throw $message
    }
}finally{Pop-Location}
