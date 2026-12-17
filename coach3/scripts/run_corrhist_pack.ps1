<#
Coach 3 correction history pack: coach3-corrhist-v3 vs coach3-baseline-v3.

fastchess, tc 10+0.1, 750 opening pairs (1,500 games, each opening with both
colours), 8moves_v3 book in random order, Hash 16, OpeningVariety off on both
engines. Keep this script in the folder with both engines.

Run: double-click RUN_CORRHIST_PACK.cmd, or from PowerShell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\run_corrhist_pack.ps1
Options: -Concurrency 18  -Pairs 750  -FastChess <path>  -Book <path>  -SkipCheck

If fastchess.exe or 8moves_v3.pgn is not found next to this folder or in your
Desktop, Downloads or Documents folders, the script asks for the path.
A stopped run can be resumed by running the script again.
#>
param(
    [int]$Concurrency = 18,
    [int]$Pairs = 750,
    [string]$FastChess = "",
    [string]$Book = "",
    [switch]$SkipCheck
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$cand = Join-Path $here "coach3-corrhist-v3.exe"
$base = Join-Path $here "coach3-baseline-v3.exe"
foreach ($exe in @($cand, $base)) {
    if (-not (Test-Path $exe -PathType Leaf)) {
        throw "Missing $exe. Keep this script in the folder with both engines."
    }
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
    while (-not $found) {
        $answer = (Read-Host "Where is $what ($name)? Paste its full path").Trim().Trim('"')
        if ($answer -and (Test-Path $answer -PathType Leaf)) { $found = (Resolve-Path $answer).Path }
        else { Write-Host "Not found: $answer" -ForegroundColor Red }
    }
    Write-Host ("Using {0}: {1}" -f $what, $found) -ForegroundColor Cyan
    return $found
}

function Get-MatchArgs([int]$rounds, [int]$threads, [string]$pgn) {
    return @(
        "-engine", "cmd=$cand", "name=coach3-corrhist-v3",
        "-engine", "cmd=$base", "name=coach3-baseline-v3",
        "-each", "proto=uci", "tc=10+0.1", "option.Hash=16", "option.OpeningVariety=false",
        "-openings", "file=$Book", "format=pgn", "order=random",
        "-games", "2", "-repeat",
        "-rounds", "$rounds",
        "-concurrency", "$threads",
        "-ratinginterval", "10",
        "-pgnout", "file=$pgn"
    )
}

$out = Join-Path $here "matches\corrhist_vs_baseline_10p01"
New-Item -ItemType Directory -Force -Path $out | Out-Null
$log = Join-Path $out "match.log"
$resume = Test-Path (Join-Path $out "config.json")

if ($resume) {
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
            if ($go.Line -match "wtime 10100") {
                Write-Host "wtime 10100: the clock is right." -ForegroundColor Green
            } else {
                Write-Host "The first go does not show wtime 10100. Check before going on." -ForegroundColor Red
            }
        } else {
            Write-Host "fastchess did not log the go command, so the clock could not be checked." -ForegroundColor Yellow
            Write-Host "The check's own output is in $check" -ForegroundColor Yellow
        }
        Read-Host "Press Enter to start the full match, or Ctrl+C to stop"
    }

    $games = 2 * $Pairs
    Write-Host ""
    Write-Host "Starting $games games, $Concurrency at once. Results: $out" -ForegroundColor Cyan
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
$verdict =
    if ($n -lt 2 * $Pairs) { "Not finished: $n of $(2 * $Pairs) games. Run the script again to resume." }
    elseif ($pct -gt 50) { "PASS: correction history scored above 50%." }
    elseif ($pct -ge 48) { "NEAR MISS: 48 to 50%, retest once." }
    else { "REJECT: below 48%." }
$summary = @(
    "Coach 3 correction history pack: coach3-corrhist-v3 vs coach3-baseline-v3",
    ("Games: {0}, corrhist score {1}%" -f $n, $pct),
    $(if ($elo) { $elo.Line.Trim() } else { "" }),
    $verdict
)
$summary | Set-Content (Join-Path $out "SUMMARY.txt")
Write-Host ""
$summary | ForEach-Object { Write-Host $_ -ForegroundColor Yellow }
