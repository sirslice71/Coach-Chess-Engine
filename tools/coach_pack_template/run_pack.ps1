<#
Shared paired candidate runner. Native pentanomial SPRT by default, capped at1500.
-FullRun is a separate declared fixed1500 confirmation, never continuation after a boundary.
Existing results are not retrofitted. Engine and book hashes must match the manifest.
#>
param(
    [string]$TC = "10+0.1",
    [string]$CandidateExe = "",
    [string]$CandidateName = "",
    [string]$CandidateOption = "",
    [string]$BaselineExe = "",
    [string]$BaselineName = "",
    [string]$BaselineOption = "",
    [string]$Tag = "",
    [int]$Concurrency = 18,
    [int]$Pairs = 750,
    [string]$FastChess = "",
    [string]$Book = "",
    [switch]$SkipCheck,
    [switch]$FullRun
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$manifest = Get-Content -LiteralPath (Join-Path $here "MANIFEST.json") -Raw | ConvertFrom-Json
Import-Module (Join-Path $here 'PackSprt.psm1') -Force
$spec=Get-CoachSprtSpec $TC
if ($Pairs -ne 750) {throw 'Production pack cap is fixed at750 paired rounds /1500games'}
if ($TC -notin $manifest.sprtPack.clocks) {throw 'This clock is not declared for this experiment'}
if (-not $CandidateExe) {$CandidateExe=$manifest.candidate.file}
if (-not $BaselineExe) {$BaselineExe=$manifest.control.file}
if (-not $CandidateName) {$CandidateName=$manifest.sprtPack.candidateName}
if (-not $BaselineName) {$BaselineName=$manifest.sprtPack.controlName}
if (-not $CandidateOption) {$CandidateOption=$manifest.sprtPack.candidateOptions}
if (-not $BaselineOption) {$BaselineOption=$manifest.sprtPack.controlOptions}
if (-not $Tag) {$Tag=$manifest.sprtPack.tag}
$Tag += $(if($FullRun){'_fixed1500'}else{'_sprt'})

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

function Get-MatchArgs([int]$rounds, [int]$threads, [string]$pgn, [bool]$Sequential=$false) {
    $argsList = @(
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
    if ($Sequential) { $argsList += Get-CoachSprtArgs $spec }
    return $argsList
}

$mode=if($FullRun){"fixed1500"}else{"sprt"}
$tcTag = $TC.Replace("+", "p").Replace(".", "")
$matchRoot = [IO.Path]::GetFullPath((Join-Path $here "matches"))
$out = [IO.Path]::GetFullPath((Join-Path $matchRoot "$($Tag)_$tcTag"))
if (-not $out.StartsWith($matchRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw "Match output must stay under the pack matches folder"
}
New-Item -ItemType Directory -Force -Path $out | Out-Null
$log = Join-Path $out "match.log"
$resume = Test-Path (Join-Path $out "config.json")
if ((Test-Path -LiteralPath (Join-Path $out 'SUMMARY.txt.json')) -and $resume) {
    $last=Get-Content -LiteralPath (Join-Path $out 'SUMMARY.txt.json') -Raw | ConvertFrom-Json
    if ($last.Verdict -in @('PASS','REJECT','INCONCLUSIVE')) {throw 'This experiment already finished. Do not continue after a boundary or reroll it; use a separately declared confirmation experiment.'}
}
if ($resume -and (Test-Path -LiteralPath $log)) {
    foreach ($priorEvents in @(Get-ChildItem -LiteralPath $out -Filter 'events-*.ndjson' -File)) {
        $prior=Get-CoachPackSummary $log $priorEvents.FullName (2*$Pairs) (-not $FullRun)
        if ($prior.Verdict -in @('PASS','REJECT','INCONCLUSIVE')) {throw 'Native events show this experiment already finished; do not resume it'}
    }
}
$policyPath=Join-Path $out 'SPRT-POLICY.json'
$policy=@{ mode=$mode; tc=$TC; cap=2*$Pairs; model='logistic'; penta=$true; alpha=0.05; beta=0.05; elo0=0; elo1=$spec.Elo1 }
if ($resume) {
    if (-not(Test-Path -LiteralPath $policyPath)) { throw 'Legacy run has no SPRT policy. Start in a fresh folder; never retrofit a live/completed run.' }
    $old=Get-Content -LiteralPath $policyPath -Raw | ConvertFrom-Json
    foreach($key in $policy.Keys) { if ([string]$old.$key -ne [string]$policy[$key]) {throw "Resume policy mismatch: $key"} }
    $saved=Get-Content -LiteralPath (Join-Path $out 'config.json') -Raw | ConvertFrom-Json
    if ([bool]$saved.sprt.enabled -ne (-not $FullRun)) {throw 'Saved fastchess SPRT mode does not match this pack'}
    if (-not $FullRun) {
        foreach($key in @('elo0','elo1','alpha','beta','model')) {
            if ([string]$saved.sprt.$key -ne [string]$policy[$key]) {throw "Saved fastchess SPRT mismatch: $key"}
        }
    }
}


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

$policy | ConvertTo-Json | Set-Content -LiteralPath $policyPath
$events=Join-Path $out ('events-'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff')+'.ndjson')
$FastChess = Resolve-PackFile $FastChess "fastchess.exe" "fastchess"
if ((Get-FileHash -LiteralPath $FastChess -Algorithm SHA256).Hash.ToLowerInvariant() -ne 'a7aa6762058e1f699809e9f3d1a35b609e90dbb2c3dde32d99099d641780eb9b') {throw 'Use pinned fastchess v1.8.3-alpha; another version is not validated for native SPRT finish events'}

$ErrorActionPreference = "Continue"
if ($resume) {
    Push-Location $out
    try {
        Write-Host "Resuming from fastchess's autosave." -ForegroundColor Cyan
        & $FastChess -config file=config.json -events "file=$events" info=false | Tee-Object -FilePath $log -Append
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
        $mainArgs = (Get-MatchArgs $Pairs $Concurrency (Join-Path $out "games.pgn") (-not $FullRun)) + @("-events","file=$events","info=false")
        & $FastChess @mainArgs | Tee-Object -FilePath $log -Append
    } finally { Pop-Location }
}

if ($LASTEXITCODE -ne 0) { throw "fastchess exited with status $LASTEXITCODE; inspect the match log before resuming" }

$summary=Write-CoachPackSummary -LogPath $log -EventsPath $events -OutputPath (Join-Path $out 'SUMMARY.txt') -Cap (2*$Pairs) -SprtEnabled (-not $FullRun)
