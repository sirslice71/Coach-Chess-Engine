<#
Coach 3 match pack runner: plays a candidate against a baseline with fastchess.

Defaults are the time-management pack: coach3-v3.exe with TimeManagerV2 on
against the same engine with it off (both include correction history).
fastchess, 750 opening pairs (1,500 games, each opening with both colours),
8moves_v3 book in random order, Hash 16, OpeningVariety off on both engines.
Keep this script in the folder with the engine.

Run: double-click RUN_TM2_PACK_10s.cmd (10+0.1) or RUN_TM2_PACK_60s.cmd
(60+0.6), or from PowerShell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\run_pack.ps1 -TC 10+0.1
Options: -TC 10+0.1  -Concurrency 18  -Pairs 750  -FastChess <path>  -Book <path>  -SkipCheck
         -Sprt "elo0=0 elo1=10 alpha=0.05 beta=0.05"  (stop early once fastchess's
         SPRT decides; Pairs is then the most games it plays)
         -OutRoot <folder>  (where the match folder goes; default matches\ here)
         -Unattended  (no questions: resumes a stopped run, skips the clock
         check, and stops with an error if fastchess or the book is missing)
         -BaselineNotCoach  (the baseline is another engine: OpeningVariety is
         sent to the candidate only)
Engine paths may be full paths or names of files next to this script.

If fastchess.exe or 8moves_v3.pgn is not found next to this folder or in your
Desktop, Downloads or Documents folders, the script asks for the path.
A stopped run can be resumed by running the same launcher again.
#>
param(
    [string]$TC = "10+0.1",
    [string]$CandidateExe = "coach3-v3.exe",
    [string]$CandidateName = "coach3-tm2",
    [string]$CandidateOption = "TimeManagerV2=true",
    [string]$BaselineExe = "coach3-v3.exe",
    [string]$BaselineName = "coach3",
    [string]$BaselineOption = "TimeManagerV2=false",
    [string]$Tag = "tm2_vs_corrhist",
    [int]$Concurrency = 18,
    [int]$Pairs = 750,
    [string]$FastChess = "",
    [string]$Book = "",
    [switch]$SkipCheck,
    [string]$Sprt = "",
    [string]$OutRoot = "",
    [switch]$Unattended,
    [switch]$BaselineNotCoach
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
if ($Unattended) { $SkipCheck = $true }
$cand = if ([IO.Path]::IsPathRooted($CandidateExe)) { $CandidateExe } else { Join-Path $here $CandidateExe }
$base = if ([IO.Path]::IsPathRooted($BaselineExe)) { $BaselineExe } else { Join-Path $here $BaselineExe }
foreach ($exe in @($cand, $base)) {
    if (-not (Test-Path $exe -PathType Leaf)) {
        throw "Missing $exe. Keep this script in the folder with the engines."
    }
}
if ($TC -notmatch '^(\d+(?:\.\d+)?)\+(\d+(?:\.\d+)?)$') { throw "TC must look like 10+0.1, not $TC" }
$inv = [Globalization.CultureInfo]::InvariantCulture
$firstWtime = [int][math]::Round(([double]::Parse($Matches[1], $inv) + [double]::Parse($Matches[2], $inv)) * 1000)
function Get-EngineArgs([string]$exe, [string]$name, [string]$options) {
    $list = @("-engine", "cmd=$exe", "name=$name")
    foreach ($o in ($options -split ';')) { if ($o.Trim()) { $list += "option.$($o.Trim())" } }
    return $list
}

function Find-PackFile([string]$name) {
    $parent = Split-Path -Parent $here
    foreach ($root in @($here, $parent)) {
        foreach ($sub in @("", "fastchess", "books", "tools")) {
            $p = if ($sub) { Join-Path (Join-Path $root $sub) $name } else { Join-Path $root $name }
            if (Test-Path $p -PathType Leaf) { return (Resolve-Path $p).Path }
        }
    }
    if ($name -like "*.exe") {
        $cmd = Get-Command $name -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($cmd) { return $cmd.Source }
    }
    $places = @(
        (Join-Path $env:USERPROFILE "Desktop"),
        (Join-Path $env:USERPROFILE "OneDrive\Desktop"),
        (Join-Path $env:USERPROFILE "Downloads"),
        (Join-Path $env:USERPROFILE "Documents"),
        (Join-Path $env:USERPROFILE "OneDrive\Documents"),
        "C:\fastchess", "C:\chess"
    )
    foreach ($dir in $places) {
        if (-not (Test-Path $dir -PathType Container)) { continue }
        Write-Host "Looking for $name in $dir ..."
        $hit = Get-ChildItem -Path $dir -Filter $name -Recurse -Depth 5 -File -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($hit) { return $hit.FullName }
    }
    return $null
}

function Resolve-PackFile([string]$given, [string]$name, [string]$what) {
    $found = $null
    if ($given) {
        if (Test-Path $given -PathType Leaf) { $found = (Resolve-Path $given).Path }
        else { Write-Host "Not found: $given" -ForegroundColor Red }
    }
    if (-not $found) { $found = Find-PackFile $name }
    if (-not $found -and $Unattended) { throw "Could not find $what ($name)." }
    while (-not $found) {
        $answer = (Read-Host "Where is $what ($name)? Paste its full path").Trim().Trim('"')
        if ($answer -and (Test-Path $answer -PathType Leaf)) { $found = (Resolve-Path $answer).Path }
        else { Write-Host "Not found: $answer" -ForegroundColor Red }
    }
    Write-Host ("Using {0}: {1}" -f $what, $found) -ForegroundColor Cyan
    return $found
}

function Get-MatchArgs([int]$rounds, [int]$threads, [string]$pgn) {
    $sprtArgs = @()
    if ($Sprt) { $sprtArgs = @("-sprt") + @($Sprt -split '\s+' | Where-Object { $_ }) }
    $candOptions = $CandidateOption
    $eachVariety = @("option.OpeningVariety=false")
    if ($BaselineNotCoach) {
        $candOptions = (@($CandidateOption, "OpeningVariety=false") | Where-Object { $_ }) -join ";"
        $eachVariety = @()
    }
    return @(
        (Get-EngineArgs $cand $CandidateName $candOptions) +
        (Get-EngineArgs $base $BaselineName $BaselineOption) + @(
        "-each", "proto=uci", "tc=$TC", "option.Hash=16") + $eachVariety + @(
        "-openings", "file=$Book", "format=pgn", "order=random",
        "-games", "2", "-repeat",
        "-rounds", "$rounds",
        "-concurrency", "$threads",
        "-ratinginterval", "10",
        "-pgnout", "file=$pgn"
    ) + $sprtArgs)
}

$tcTag = $TC.Replace("+", "p").Replace(".", "")
$matchRoot = if ($OutRoot) { $OutRoot } else { Join-Path $here "matches" }
$out = Join-Path $matchRoot "$($Tag)_$tcTag"
New-Item -ItemType Directory -Force -Path $out | Out-Null
$log = Join-Path $out "match.log"
$resume = Test-Path (Join-Path $out "config.json")

if ($resume -and -not $Unattended) {
    $ans = Read-Host "A stopped run was found in $out. Resume it? (Y/n)"
    if ($ans -match '^[Nn]') {
        $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
        $old = "$out-old-$stamp"
        Move-Item $out $old
        Write-Host "Moved the old run to $old"
        New-Item -ItemType Directory -Force -Path $out | Out-Null
        $resume = $false
    }
}

$FastChess = Resolve-PackFile $FastChess "fastchess.exe" "fastchess"

$ErrorActionPreference = "Continue"
if ($resume) {
    Push-Location $out
    try {
        Write-Host "Resuming from fastchess's autosave." -ForegroundColor Cyan
        & $FastChess -config file=config.json | Tee-Object -FilePath $log -Append
    } finally { Pop-Location }
} else {
    $Book = Resolve-PackFile $Book "8moves_v3.pgn" "the 8moves_v3 opening book"

    if (-not $SkipCheck) {
        Write-Host ""
        Write-Host "Clock check: playing 2 games first to see the first go command." -ForegroundColor Cyan
        $check = Join-Path $out "check"
        if (Test-Path $check) { Remove-Item $check -Recurse -Force }
        New-Item -ItemType Directory -Force -Path $check | Out-Null
        Push-Location $check
        try {
            $checkArgs = (Get-MatchArgs 1 2 (Join-Path $check "check.pgn")) +
                @("-log", "file=check.log", "level=trace", "engine=true")
            & $FastChess @checkArgs | Out-File -FilePath (Join-Path $check "check-output.txt") -Encoding utf8
            if (-not (Test-Path "check.log")) {
                $checkArgs = (Get-MatchArgs 1 2 (Join-Path $check "check.pgn")) + @("-log", "file=check.log", "level=trace")
                & $FastChess @checkArgs | Out-File -FilePath (Join-Path $check "check-output.txt") -Encoding utf8
            }
        } finally { Pop-Location }
        $go = $null
        $ov = 0
        $logFile = Join-Path $check "check.log"
        if (Test-Path $logFile) {
            $go = Select-String -Path $logFile -Pattern "go wtime" | Select-Object -First 1
            $ov = @(Select-String -Path $logFile -Pattern "OpeningVariety value false").Count
        }
        if ($go) {
            Write-Host ("First go command: " + $go.Line.Trim())
            Write-Host "OpeningVariety=false was sent $ov times (expect 4: 2 per game)."
            $tm = @(Select-String -Path $logFile -Pattern "TimeManagerV2 value").Count
            if ($tm) { Write-Host "TimeManagerV2 was set $tm times (expect 4)." }
            if ($go.Line -match "wtime $firstWtime\b") {
                Write-Host "wtime $($firstWtime): the clock is right." -ForegroundColor Green
            } else {
                Write-Host "The first go does not show wtime $($firstWtime). Check before going on." -ForegroundColor Red
            }
        } else {
            Write-Host "fastchess did not log the go command, so the clock could not be checked." -ForegroundColor Yellow
            Write-Host "The check's own output is in $check" -ForegroundColor Yellow
        }
        Read-Host "Press Enter to start the full match, or Ctrl+C to stop"
    }

    $games = 2 * $Pairs
    Write-Host ""
    Write-Host "Starting $games games at $TC, $Concurrency at once. Results: $out" -ForegroundColor Cyan
    Push-Location $out
    try {
        $mainArgs = Get-MatchArgs $Pairs $Concurrency (Join-Path $out "games.pgn")
        & $FastChess @mainArgs | Tee-Object -FilePath $log -Append
    } finally { Pop-Location }
}

$points = Select-String -Path $log -Pattern "Games: (\d+),.*Points: ([\d.]+) \(([\d.]+) ?%\)" -ErrorAction SilentlyContinue | Select-Object -Last 1
if (-not $points) {
    Write-Host "No final score found in $log." -ForegroundColor Yellow
    exit 1
}
$n = [int]$points.Matches[0].Groups[1].Value
$pct = [double]::Parse($points.Matches[0].Groups[3].Value, [Globalization.CultureInfo]::InvariantCulture)
$elo = Select-String -Path $log -Pattern "^\s*Elo:.*" | Select-Object -Last 1
$sprtResult = ""
if ($Sprt) {
    # fastchess prints "LLR: 2.97 (100.9%) (-2.94, 2.94) [0.00, 10.00]".
    $llr = Select-String -Path $log -Pattern "LLR:\s*(-?[\d.]+)\s*\([\d.]+%\)\s*\((-?[\d.]+),\s*(-?[\d.]+)\)" | Select-Object -Last 1
    $said = Select-String -Path $log -Pattern "(H[01]) was accepted" | Select-Object -Last 1
    if ($said) { $sprtResult = $said.Matches[0].Groups[1].Value }
    elseif ($llr) {
        $inv = [Globalization.CultureInfo]::InvariantCulture
        $v = [double]::Parse($llr.Matches[0].Groups[1].Value, $inv)
        $lo = [double]::Parse($llr.Matches[0].Groups[2].Value, $inv)
        $hi = [double]::Parse($llr.Matches[0].Groups[3].Value, $inv)
        if ($v -ge $hi) { $sprtResult = "H1" } elseif ($v -le $lo) { $sprtResult = "H0" }
    }
}
$verdict =
    if ($sprtResult -eq "H1") { "PASS: SPRT accepted H1 ($Sprt) after $n games: $CandidateName is stronger." }
    elseif ($sprtResult -eq "H0") { "REJECT: SPRT accepted H0 ($Sprt) after $n games: $CandidateName is not stronger." }
    elseif ($n -lt 2 * $Pairs) { "Not finished: $n of $(2 * $Pairs) games. Run the script again to resume." }
    elseif ($pct -gt 50) { "PASS: $CandidateName scored above 50%." }
    elseif ($pct -ge 48) { "NEAR MISS: 48 to 50%, retest once." }
    else { "REJECT: below 48%." }
$summary = @(
    "Coach pack: $CandidateName ($CandidateOption) vs $BaselineName ($BaselineOption) at $TC",
    ("Games: {0}, {1} score {2}%" -f $n, $CandidateName, $pct),
    $(if ($elo) { $elo.Line.Trim() } else { "" }),
    $verdict
)
$summary | Set-Content (Join-Path $out "SUMMARY.txt")
Write-Host ""
$summary | ForEach-Object { Write-Host $_ -ForegroundColor Yellow }
