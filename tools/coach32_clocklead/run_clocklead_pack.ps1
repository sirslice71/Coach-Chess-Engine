<#
Clock-lead option ON versus released Coach 3.1.0; no G2 or PV-cache code.
750 paired starts / 1,500 games; fastchess, 8moves_v3.pgn, Hash 16,
OpeningVariety=false and TimeManagerV2=false on both, concurrency 18 (same as KS pack).
Double-click RUN_CLOCKLEAD_PACK_10s.cmd or RUN_CLOCKLEAD_PACK_60s.cmd.
The script locates your existing fastchess/book or asks for their paths.
A two-game clock check precedes the main match; no main match starts until Enter.
Run again to resume; choose N to archive a completed run for the one allowed retest.
#>
param(
    [string]$TC = "10+0.1",
    [string]$CandidateExe = "coach32-clocklead-v3.exe",
    [string]$CandidateName = "Coach3.2-ClockLead",
    [string]$CandidateOption = "ClockLeadExtension=true;TimeManagerV2=false;KingSafety=true",
    [string]$BaselineExe = "Coach-3.1.0.exe",
    [string]$BaselineName = "Coach3.1.0",
    [string]$BaselineOption = "TimeManagerV2=false;KingSafety=true",
    [string]$Tag = "clocklead_vs_31",
    [int]$Concurrency = 18,
    [int]$Pairs = 750,
    [string]$FastChess = "",
    [string]$Book = "",
    [switch]$SkipCheck
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$manifest = Get-Content -LiteralPath (Join-Path $here "MANIFEST.json") -Raw | ConvertFrom-Json
foreach ($entry in @($manifest.candidate, $manifest.control)) {
    $path = Join-Path $here $entry.file
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -ne $entry.sha256) {
        throw "Pack executable hash mismatch: $($entry.file)"
    }
}

$cand = Join-Path $here $CandidateExe
$base = Join-Path $here $BaselineExe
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
        (Get-EngineArgs $cand $CandidateName $CandidateOption) +
        (Get-EngineArgs $base $BaselineName $BaselineOption) + @(
        "-each", "proto=uci", "tc=$TC", "option.Hash=16", "option.OpeningVariety=false",
        "-openings", "file=$Book", "format=pgn", "order=random",
        "-games", "2", "-repeat",
        "-rounds", "$rounds",
        "-concurrency", "$threads",
        "-ratinginterval", "10", "-output", "format=fastchess", "-report", "penta=true",
        "-pgnout", "file=$pgn"
    ))
}

$tcTag = $TC.Replace("+", "p").Replace(".", "")
$matchRoot = [IO.Path]::GetFullPath((Join-Path $here "matches"))
$out = [IO.Path]::GetFullPath((Join-Path $matchRoot "$($Tag)_$tcTag"))
if (-not $out.StartsWith($matchRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw "Match output must stay under the pack matches folder"
}
New-Item -ItemType Directory -Force -Path $out | Out-Null
$log = Join-Path $out "match.log"
$resume = Test-Path (Join-Path $out "config.json")

if ($resume) {
    $ans = Read-Host "A stopped run was found in $out. Resume it? (Y/n)"
    if ($ans -match '^[Nn]') {
        $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
        $old = "$out-old-$stamp"
        $old = [IO.Path]::GetFullPath($old)
        if (-not $old.StartsWith($matchRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
            throw "Resume archive must stay under the pack matches folder"
        }
        Move-Item -LiteralPath $out -Destination $old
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
    if ((Get-FileHash -LiteralPath $Book -Algorithm SHA256).Hash.ToLowerInvariant() -ne "5835239f88cc2c7511b177c32392a69f3ede21819cf0616f80a7f907cd21d17e") { throw "Wrong opening book SHA-256" }

    if (-not $SkipCheck) {
        Write-Host ""
        Write-Host "Clock check: playing 2 games first to see the first go command." -ForegroundColor Cyan
        $check = Join-Path $out ("check-" + (Get-Date -Format "yyyyMMdd-HHmmss-fff"))
        $check = [IO.Path]::GetFullPath($check)
        if (-not $check.StartsWith($out + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
            throw "Clock-check output must stay under the current match"
        }
        if (Test-Path -LiteralPath $check) { Remove-Item -LiteralPath $check -Recurse -Force }
        New-Item -ItemType Directory -Force -Path $check | Out-Null
        Push-Location $check
        try {
            $checkArgs = (Get-MatchArgs 1 2 (Join-Path $check "check.pgn")) +
                @("-log", "file=check.log", "level=trace", "engine=true", "compress=false")
            & $FastChess @checkArgs | Out-File -FilePath (Join-Path $check "check-output.txt") -Encoding utf8
            if (-not (Test-Path "check.log")) {
                $checkArgs = (Get-MatchArgs 1 2 (Join-Path $check "check.pgn")) + @("-log", "file=check.log", "level=trace", "compress=false")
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

if ($LASTEXITCODE -ne 0) { throw "fastchess exited with status $LASTEXITCODE; inspect the match log before resuming" }

$points = Select-String -Path $log -Pattern "Games: (\d+),.*Points: ([\d.]+) \(([\d.]+) ?%\)" -ErrorAction SilentlyContinue | Select-Object -Last 1
if (-not $points) {
    Write-Host "No final score found in $log." -ForegroundColor Yellow
    exit 1
}
$n = [int]$points.Matches[0].Groups[1].Value
$pct = [double]::Parse($points.Matches[0].Groups[3].Value, [Globalization.CultureInfo]::InvariantCulture)
$elo = Select-String -Path $log -Pattern "^\s*Elo:.*" | Select-Object -Last 1
$penta = Select-String -Path $log -Pattern "Ptnml|pentanomial" | Select-Object -Last 1
$verdict =
    if ($n -lt 2 * $Pairs) { "Not finished: $n of $(2 * $Pairs) games. Run the script again to resume." }
    elseif ($pct -gt 50) { "PASS: $CandidateName scored above 50%." }
    elseif ($pct -ge 48) { "NEAR MISS: 48 to 50%, retest once." }
    else { "REJECT: below 48%." }
$summary = @(
    "Coach 3 pack: $CandidateName ($CandidateOption) vs $BaselineName ($BaselineOption) at $TC",
    ("Games: {0}, {1} score {2}%" -f $n, $CandidateName, $pct),
    $(if ($elo) { $elo.Line.Trim() } else { "" }),
    $(if ($penta) { $penta.Line.Trim() } else { "" }),
    $verdict
)
$summary | Set-Content (Join-Path $out "SUMMARY.txt")
Write-Host ""
$summary | ForEach-Object { Write-Host $_ -ForegroundColor Yellow }
