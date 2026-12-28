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
         -ClockCheck  (with -Unattended: still play the 2-game clock check,
         without the Enter prompt, and stop if the first go has the wrong
         wtime, fastchess logged no go at all, or an option of the candidate
         or baseline was not sent to that engine once per game)
         -BaselineNotCoach  (the baseline is another engine: OpeningVariety is
         sent to the candidate only)
         -Srand <n>  (fixed seed for the book order, so two matches get the
         same openings in the same order)
Engine paths may be full paths or names of files next to this script.

If fastchess.exe or 8moves_v3.pgn is not found next to this folder or in your
Desktop, Downloads or Documents folders, the script asks for the path.
A stopped run can be resumed by running the same launcher again. It resumes
only when the engines, nets, options, TC, Pairs and SPRT are all unchanged
(they are saved in settings.txt in the match folder). Otherwise the old run is
kept as <folder>-old-<time> and a new one starts (unattended), or you are
asked (attended). A resumed run uses the current -Concurrency.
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
    [switch]$ClockCheck,
    [switch]$BaselineNotCoach,
    [int]$Srand = 0
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
if ($Unattended -and -not $ClockCheck) { $SkipCheck = $true }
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
    ) + $(if ($Srand -gt 0) { @("-srand", "$Srand") } else { @() }) + $sprtArgs)
}

$tcTag = $TC.Replace("+", "p").Replace(".", "")
$matchRoot = if ($OutRoot) { $OutRoot } else { Join-Path $here "matches" }
$out = Join-Path $matchRoot "$($Tag)_$tcTag"
New-Item -ItemType Directory -Force -Path $out | Out-Null
$log = Join-Path $out "match.log"
$settingsFile = Join-Path $out "settings.txt"
$resume = Test-Path (Join-Path $out "config.json")

# Everything that decides what the match measures. fastchess resumes from its
# own config.json, which keeps the old engines, cap and SPRT, so a stopped run
# is resumed only when all of this is unchanged.
function Get-Sha([string]$path) { (Get-FileHash -Algorithm SHA256 $path).Hash.ToLower() }
function Get-OptionFiles([string]$options) {
    $list = @()
    foreach ($o in ($options -split ';')) {
        if ($o -match '^\s*EvalFile=(.+?)\s*$' -and (Test-Path $Matches[1] -PathType Leaf)) {
            $list += "net $($Matches[1]) sha256 $(Get-Sha $Matches[1])"
        }
    }
    return ($list -join ", ")
}
$wanted = @(
    "candidate: $CandidateName, exe sha256 $(Get-Sha $cand), options $CandidateOption",
    "candidate files: $(Get-OptionFiles $CandidateOption)",
    "baseline: $BaselineName, exe sha256 $(Get-Sha $base), options $BaselineOption",
    "baseline files: $(Get-OptionFiles $BaselineOption)",
    "tc: $TC",
    "pairs: $Pairs",
    "sprt: $Sprt",
    "baseline not coach: $([bool]$BaselineNotCoach)"
)
if ($Srand -gt 0) { $wanted += "srand: $Srand" }

function Move-OldRun([string]$why) {
    $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
    $old = "$out-old-$stamp"
    Move-Item $out $old
    if ($why) { Set-Content -Path (Join-Path $old "WHY-NOT-RESUMED.txt") -Value $why }
    Write-Host "Kept the old run as $old"
    New-Item -ItemType Directory -Force -Path $out | Out-Null
}

if (-not $resume -and (Get-ChildItem -Path $out -Force -ErrorAction SilentlyContinue)) {
    # Files without fastchess's autosave: a run that stopped before saving.
    # Its log would mix into this run's score, so keep it aside.
    Move-OldRun "Left over from a run that stopped before fastchess saved its progress."
}
if ($resume) {
    $why = ""
    if (-not (Test-Path $settingsFile)) {
        $why = "It was saved by an older script, so its settings can't be checked."
    } else {
        $have = @(Get-Content $settingsFile | Where-Object { $_ -notmatch '^concurrency:' })
        $was = @($have | Where-Object { $_ -notin $wanted })
        $now = @($wanted | Where-Object { $_ -notin $have })
        if ($was.Count -or $now.Count) {
            $why = "Its settings differ from this run's. Saved: " + ($was -join "; ") + ". Now: " + ($now -join "; ") + "."
        }
    }
    if ($why) {
        Write-Host "A stopped run was found in $out. $why" -ForegroundColor Yellow
        if ($Unattended) {
            Write-Host "Starting a new run; the old one is kept." -ForegroundColor Yellow
            Move-OldRun $why
            $resume = $false
        } else {
            $ans = Read-Host "Resume it anyway (R), start a new run and keep the old one (N), or stop (S)? (R/N/S)"
            if ($ans -match '^[Nn]') { Move-OldRun $why; $resume = $false }
            elseif ($ans -notmatch '^[Rr]') { Write-Host "Stopped; nothing changed."; exit 1 }
        }
    } elseif (-not $Unattended) {
        $ans = Read-Host "A stopped run with the same settings was found in $out. Resume it? (Y/n)"
        if ($ans -match '^[Nn]') { Move-OldRun ""; $resume = $false }
    }
}

$FastChess = Resolve-PackFile $FastChess "fastchess.exe" "fastchess"

# Runs fastchess, writing everything to match.log. fastchess's warnings about
# an engine's PV (a line of moves that goes on after a repetition, a mate and
# so on) come as four lines each and can flood the window, so they go to the
# log only, with a count on screen now and then; everything else shows.
function Invoke-FastChess([string[]]$fcArgs) {
    $writer = New-Object System.IO.StreamWriter($log, $true)
    $writer.AutoFlush = $true
    $hiding = $false
    $hidden = 0
    try {
        & $FastChess @fcArgs | ForEach-Object {
            $line = "$_"
            $writer.WriteLine($line)
            if ($line -match '^Warning; (.*\bPV\b|Bestmove does not match|Incomplete mating|Too long mating|Mating PV|Sign mismatch in mate)') {
                $hiding = $true
                $hidden++
                if ($hidden % 200 -eq 1) {
                    Write-Host "($hidden warning(s) about an engine's PV so far; they go to match.log only)" -ForegroundColor DarkGray
                }
                return
            }
            if ($hiding -and $line -match '^(Infos?|Position|Moves); ') { return }
            $hiding = $false
            Write-Host $line
        }
    } finally { $writer.Close() }
}
if (Get-Process coach4-trainer -ErrorAction SilentlyContinue) {
    Write-Host "A net is training on this PC. With $Concurrency games at once, games may be lost on time;" -ForegroundColor Yellow
    Write-Host "SUMMARY.txt will show how many. Lower -Concurrency if that matters." -ForegroundColor Yellow
}

$ErrorActionPreference = "Continue"
# Power can fail between fastchess finishing and SUMMARY.txt being committed.
# Rebuild the summary from the completed log. The controller independently
# requires matching raw autosave counts before acting on the result.
$finalLog = $false
if ($resume -and $Unattended -and $Tag -like 'net_loop-*_vs_*' -and (Test-Path $log)) {
    $tail = @(Get-Content $log -Tail 24)
    $finalLog = ($tail -match '^Finished match') -and
        (($tail -match "^Games: $(2*$Pairs),") -or ($Sprt -and ($tail -match 'H[01] was accepted')))
}
if ($finalLog) {
    Write-Host 'Recovering the finished pack summary from match.log'
} elseif ($resume) {
    Push-Location $out
    try {
        Write-Host "Resuming from fastchess's autosave, $Concurrency at once." -ForegroundColor Cyan
        Set-Content -Path $settingsFile -Value ($wanted + "concurrency: $Concurrency")
        # Options after -config override the saved ones.
        Invoke-FastChess @("-config", "file=config.json", "-concurrency", "$Concurrency")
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
        # Every option under test must reach its own engine: each Name=Value
        # of the candidate and of the baseline, once per game (2 games), on
        # fastchess's "[Engine] ... <name> <--- setoption ..." lines.
        $expected = @()
        foreach ($side in @(@($CandidateName, $CandidateOption), @($BaselineName, $BaselineOption))) {
            foreach ($o in ($side[1] -split ';')) {
                $parts = $o.Trim() -split '=', 2
                if ($parts.Count -ne 2 -or -not $parts[0].Trim()) { continue }
                $expected += [pscustomobject]@{ Engine = $side[0]; Line = "setoption name $($parts[0].Trim()) value $($parts[1].Trim())" }
            }
        }
        $optionProblems = @()
        if (Test-Path $logFile) {
            foreach ($e in $expected) {
                $pattern = '\s' + [regex]::Escape($e.Engine) + ' <--- ' + [regex]::Escape($e.Line) + '(\s|$)'
                $sent = @(Select-String -Path $logFile -Pattern $pattern).Count
                if ($sent -ne 2) { $optionProblems += "$($e.Engine) got '$($e.Line)' $sent times (expect 2)" }
            }
        }
        $clockOk = $false
        if ($go) {
            $optionLine = if ($optionProblems) { "Options not sent as expected: " + ($optionProblems -join "; ") } else { "Options under test: each sent as expected ($($expected.Count) checked)" }
            Set-Content -Path (Join-Path $out "clock-check.txt") -Value @("First go command: $($go.Line.Trim())", "Expected: wtime $firstWtime", $optionLine)
            Write-Host ("First go command: " + $go.Line.Trim())
            Write-Host "OpeningVariety=false was sent $ov times (expect 4: 2 per game)."
            if ($optionProblems) {
                foreach ($p in $optionProblems) { Write-Host "Option check: $p." -ForegroundColor Red }
            } elseif ($expected.Count) {
                Write-Host "Options under test: all $($expected.Count) reached their engines in both games." -ForegroundColor Green
            }
            if ($go.Line -match "wtime $firstWtime\b") {
                Write-Host "wtime $($firstWtime): the clock is right." -ForegroundColor Green
                $clockOk = $true
            } else {
                Write-Host "The first go does not show wtime $($firstWtime). Check before going on." -ForegroundColor Red
            }
        } else {
            Write-Host "fastchess did not log the go command, so the clock could not be checked." -ForegroundColor Yellow
            Write-Host "The check's own output is in $check" -ForegroundColor Yellow
        }
        if (-not $Unattended) { Read-Host "Press Enter to start the full match, or Ctrl+C to stop" }
        elseif (-not $go) { throw "fastchess logged no go command in the clock check, so the clock could not be checked (see $check). Not starting the match." }
        elseif (-not $clockOk) { throw "The clock check's first go does not show wtime $firstWtime (see $check). Not starting the match." }
        elseif ($optionProblems) { throw "The clock check found options that did not reach the engines as expected: $($optionProblems -join '; ') (see $check). Not starting the match." }
    }

    $games = 2 * $Pairs
    Write-Host ""
    Write-Host "Starting $games games at $TC, $Concurrency at once. Results: $out" -ForegroundColor Cyan
    Set-Content -Path $settingsFile -Value ($wanted + "concurrency: $Concurrency")
    Push-Location $out
    try {
        $mainArgs = Get-MatchArgs $Pairs $Concurrency (Join-Path $out "games.pgn")
        Invoke-FastChess $mainArgs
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
    # fastchess prints "LLR: 2.97 (100.9%) (-2.94, 2.94) [0.00, 10.00]", and a
    # negative percentage with a negative LLR ("LLR: -1.20 (-40.8%) ...").
    $llr = Select-String -Path $log -Pattern "LLR:\s*(-?[\d.]+)\s*\(-?[\d.]+%\)\s*\((-?[\d.]+),\s*(-?[\d.]+)\)" | Select-Object -Last 1
    # Only fastchess's own "H1/H0 was accepted" line decides: it compares the
    # exact LLR, while the printed one is rounded (2.94 is not yet 2.9444).
    $said = Select-String -Path $log -Pattern "(H[01]) was accepted" | Select-Object -Last 1
    if ($said) { $sprtResult = $said.Matches[0].Groups[1].Value }
}
$verdict =
    if ($sprtResult -eq "H1") { "PASS: SPRT accepted H1 ($Sprt) after $n games: $CandidateName is stronger." }
    elseif ($sprtResult -eq "H0") { "REJECT: SPRT accepted H0 ($Sprt) after $n games: $CandidateName is not stronger." }
    elseif ($n -lt 2 * $Pairs) { "Not finished: $n of $(2 * $Pairs) games. Run the script again to resume." }
    elseif ($Sprt) {
        $llrText = if ($llr) { " (LLR $($llr.Matches[0].Groups[1].Value) of $($llr.Matches[0].Groups[3].Value))" } else { "" }
        "UNDECIDED: the SPRT did not decide in $n games$llrText; $CandidateName scored $pct%. Not a pass: raise the game limit to settle it."
    }
    elseif ($pct -gt 50) { "PASS: $CandidateName scored above 50%." }
    elseif ($pct -ge 48) { "NEAR MISS: 48 to 50%, retest once." }
    else { "REJECT: below 48%." }
# Games each engine lost on time, by a crash or stall, or by an illegal move,
# from the Termination tags fastchess writes in games.pgn.
function Get-PgnLosses([string]$pgnPath) {
    $result = [ordered]@{}
    if (-not (Test-Path $pgnPath)) { return $result }
    $white = $null; $black = $null; $res = $null; $term = $null
    $flush = {
        if ($term -and $res -in @("1-0", "0-1")) {
            $loser = if ($res -eq "1-0") { $black } else { $white }
            $kind = switch ($term) { "time forfeit" { 0 } "abandoned" { 1 } "illegal move" { 2 } default { -1 } }
            if ($loser -and $kind -ge 0) {
                if (-not $result.Contains($loser)) { $result[$loser] = @(0, 0, 0) }
                $result[$loser][$kind]++
            }
        }
    }
    foreach ($line in [System.IO.File]::ReadLines($pgnPath)) {
        if ($line -match '^\[Event ') { . $flush; $white = $null; $black = $null; $res = $null; $term = $null }
        elseif ($line -match '^\[White "(.*)"\]') { $white = $Matches[1] }
        elseif ($line -match '^\[Black "(.*)"\]') { $black = $Matches[1] }
        elseif ($line -match '^\[Result "(.*)"\]') { $res = $Matches[1] }
        elseif ($line -match '^\[Termination "(.*)"\]') { $term = $Matches[1] }
    }
    . $flush
    return $result
}
$lost = Get-PgnLosses (Join-Path $out "games.pgn")
$problems = if ($lost.Count) {
    "Time losses and crashes (from games.pgn): " + (($lost.Keys | ForEach-Object { "$_ $($lost[$_][0]) on time, $($lost[$_][1]) crashed, $($lost[$_][2]) illegal" }) -join "; ")
} else { "Time losses and crashes (from games.pgn): none" }
$lostGames = 0
foreach ($k in $lost.Keys) { $lostGames += $lost[$k][0] + $lost[$k][1] + $lost[$k][2] }
if ($n -gt 0 -and $lostGames -gt [math]::Max(2, 0.01 * $n)) {
    $problems += ". Over 1% of games: check the engines and whether the PC was too busy."
}
# Any game Coach lost on time flags the run: at quick time controls with many
# games at once, a busy PC shows up as time losses and can skew the score.
$coachNames = @($CandidateName)
if (-not $BaselineNotCoach) { $coachNames += $BaselineName }
$coachTimeLosses = 0
$timeWho = @()
foreach ($k in $lost.Keys) {
    if ($coachNames -contains $k -and $lost[$k][0] -gt 0) { $coachTimeLosses += $lost[$k][0]; $timeWho += "$k $($lost[$k][0])" }
}
$timeFlag = ""
if ($coachTimeLosses -gt 0) {
    $timeFlag = "TIME FORFEIT FLAG: Coach lost $coachTimeLosses game(s) on time ($($timeWho -join ', ')). Check that nothing else ran on this PC (training, another match) before trusting this result."
}
# PV warnings by engine (fastchess names the engine at the end of the line).
$pvWarnings = [ordered]@{}
foreach ($m in (Select-String -Path $log -Pattern '^Warning; (.*\bPV\b|Bestmove does not match|Incomplete mating|Too long mating|Mating PV).* from (.+?)\s*$')) {
    $who = $m.Matches[0].Groups[2].Value
    if (-not $pvWarnings.Contains($who)) { $pvWarnings[$who] = 0 }
    $pvWarnings[$who]++
}
if ($pvWarnings.Count) {
    $problems += ". PV warnings (in match.log, not scored): " + (($pvWarnings.Keys | ForEach-Object { "$_ $($pvWarnings[$_])" }) -join "; ")
}
$summary = @(
    "Coach pack: $CandidateName ($CandidateOption) vs $BaselineName ($BaselineOption) at $TC",
    ("Games: {0}, {1} score {2}%" -f $n, $CandidateName, $pct),
    $(if ($elo) { $elo.Line.Trim() } else { "" }),
    $verdict,
    $problems
)
if ($timeFlag) { $summary += $timeFlag }
$summaryFile = Join-Path $out "SUMMARY.txt"
$summary | Set-Content "$summaryFile.tmp"
if (Test-Path $summaryFile) { [IO.File]::Replace("$summaryFile.tmp",$summaryFile,"$summaryFile.bak") }
else { [IO.File]::Move("$summaryFile.tmp",$summaryFile) }
Write-Host ""
$summary | ForEach-Object { Write-Host $_ -ForegroundColor $(if ($_ -like "TIME FORFEIT FLAG*") { "Red" } else { "Yellow" }) }
# A finished match goes into the Elo history (history\ELO-HISTORY.txt here).
if ($verdict -notmatch '^Not finished') {
    try {
        & (Join-Path $here "elo_history.ps1") -FromMatch $out -Quiet:([bool]$Unattended)
        if ($Unattended) { Write-Host "Logged in the Elo history: $(Join-Path $here 'history\ELO-HISTORY.txt')" -ForegroundColor Cyan }
    } catch { Write-Host "The Elo history was not updated: $($_.Exception.Message)" -ForegroundColor Yellow }
}
