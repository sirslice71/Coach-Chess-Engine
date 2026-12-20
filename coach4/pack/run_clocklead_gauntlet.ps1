<#
Coach 4.0 clock-lead gauntlet: Coach with ClockLeadExtension on and Coach
with it off each play the same opponents, and their scores are compared.
Against itself the option rarely acts (neither side gets ahead on the
clock), so this measures it where it matters: against other engines.

Both versions are the same build (this branch, coach4/clock-lead, features
coach3-corrhist, coach4-nnue, coach3-king-safety, x86-64-v3, no PGO) with
the same net. Against each opponent, "on" and "off" get the same openings
in the same order (8moves_v3, fixed seed), each opening with both colours.
Every engine: 1 thread, Hash 16. Each match first plays 2 games to check
the clock, and SUMMARY.txt flags any game lost on time.

Default: 8+0.1, opponents Jackknife-2.0.0, Mantissa and Bit-Genie (names as
in engines.txt), about 4,000 games for each version (2,000 pairs split over
the opponents), 18 games at once. Then a short probe: 100 games of "on"
against the strongest opponent with Telemetry on, to count how often
clock-lead actually extended its time.

Results: pack\matches\gauntlet\GAUNTLET-RESULTS-<tc>.txt in the pack
checkout: on vs off Elo difference with its 95% error (from the pair
results, per opponent and combined), each version's score per opponent,
Coach's average thinking time per game on and off, and the probe's count.
The combined result also goes into the Elo history.

Run from the clock-lead worktree:
  powershell -NoProfile -ExecutionPolicy Bypass -File G:\coach4-clocklead\coach4\pack\run_clocklead_gauntlet.ps1 -Main G:\coach4
Run again to resume: finished matches are kept, a stopped one resumes.
Options: -TC 8+0.1  -GamesPerVersion 4000  -Opponents "Jackknife-2.0.0,Mantissa,Bit-Genie"
         -Concurrency 18  -ProbeGames 100  -Net <quantised.bin>  -Main <pack checkout>
         -FastChess <path>  -Book <path>  -SkipBuild
#>
param(
    [string]$TC = "8+0.1",
    [int]$GamesPerVersion = 4000,
    [string]$Opponents = "Jackknife-2.0.0,Mantissa,Bit-Genie",
    [int]$Concurrency = 18,
    [int]$ProbeGames = 100,
    [string]$Net = "",
    [string]$Main = "",
    [string]$FastChess = "",
    [string]$Book = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $here "..\..")).Path
$build = Join-Path $here "build"
New-Item -ItemType Directory -Force -Path $build | Out-Null
$inv = [Globalization.CultureInfo]::InvariantCulture
if ($TC -notmatch '^(\d+(?:\.\d+)?)\+(\d+(?:\.\d+)?)$') { throw "TC must look like 8+0.1, not $TC" }
$tcTag = $TC.Replace("+", "p").Replace(".", "")

# ---- The pack checkout (nets, engines, fastchess, the book, matches) ----
$mainRepo = ""
if ($Main) {
    if (-not (Test-Path (Join-Path $Main "coach4\pack") -PathType Container)) { throw "-Main $Main has no coach4\pack folder." }
    $mainRepo = (Resolve-Path $Main).Path
} else {
    $best = $null
    try {
        foreach ($line in (& git -C $repo worktree list --porcelain 2>$null)) {
            if ($line -notmatch '^worktree (.+)$') { continue }
            $w = $Matches[1].Trim() -replace '/', '\'
            if (-not (Test-Path $w -PathType Container)) { continue }
            $w = (Resolve-Path $w).Path
            if ($w.TrimEnd('\') -eq $repo.TrimEnd('\')) { continue }
            foreach ($f in @((Join-Path $w "coach4\pack\BEST_NET.txt"), (Join-Path $w "coach4\trainer\overnight\BEST_NET.txt"))) {
                if (Test-Path $f -PathType Leaf) {
                    $t = (Get-Item $f).LastWriteTime
                    if (-not $best -or $t -gt $best.Time) { $best = [pscustomobject]@{ Path = $w; Time = $t } }
                }
            }
        }
    } catch { $best = $null }
    $mainRepo = if ($best) { $best.Path } else { $repo }
}
$mainPack = Join-Path $mainRepo "coach4\pack"
Write-Host "Pack checkout: $mainRepo" -ForegroundColor Cyan
$packDirs = @($here, $mainPack, (Join-Path $mainRepo "coach4"))
function Find-InPacks([string]$name) {
    foreach ($d in $packDirs) {
        foreach ($sub in @("", "fastchess", "books", "tools")) {
            $p = if ($sub) { Join-Path (Join-Path $d $sub) $name } else { Join-Path $d $name }
            if (Test-Path $p -PathType Leaf) { return (Resolve-Path $p).Path }
        }
    }
    return ""
}
if (-not $FastChess) { $FastChess = Find-InPacks "fastchess.exe" }
if (-not $Book) { $Book = Find-InPacks "8moves_v3.pgn" }
if (-not $FastChess -or -not (Test-Path $FastChess -PathType Leaf)) { throw "fastchess.exe not found in $mainPack; give -FastChess." }
if (-not $Book -or -not (Test-Path $Book -PathType Leaf)) { throw "8moves_v3.pgn not found in $mainPack; give -Book." }
Write-Host "fastchess: $FastChess" -ForegroundColor Cyan
Write-Host "Book: $Book" -ForegroundColor Cyan

# ---- The net ----
if (-not $Net) {
    $choices = @()
    foreach ($f in @((Join-Path $mainRepo "coach4\trainer\overnight\BEST_NET.txt"), (Join-Path $mainPack "BEST_NET.txt"))) {
        if (Test-Path $f) {
            $p = (Get-Content $f | Select-Object -First 1).Trim()
            if (Test-Path $p -PathType Leaf) { $choices += [pscustomobject]@{ Path = $p; Time = (Get-Item $f).LastWriteTime } }
        }
    }
    if (-not $choices) { throw "No BEST_NET.txt found in $mainRepo; run with -Net <quantised.bin>." }
    $Net = ($choices | Sort-Object Time -Descending | Select-Object -First 1).Path
}
$Net = (Resolve-Path $Net).Path
$netSha = (Get-FileHash -Algorithm SHA256 $Net).Hash.ToLower()
$netTag = $netSha.Substring(0, 8)
Write-Host "Net: $Net (SHA-256 $netSha)" -ForegroundColor Cyan

# ---- Opponents: engines.txt and coach4\engines in the pack checkout ----
$enginesTxt = Join-Path $mainPack "engines.txt"
if (-not (Test-Path $enginesTxt)) { $enginesTxt = Join-Path $here "engines.txt" }
$enginesDir = Join-Path $mainRepo "coach4\engines"
$listed = @{}
foreach ($raw in Get-Content $enginesTxt) {
    $line = ($raw -replace '#.*$', '').Trim()
    if (-not $line) { continue }
    $f = $line -split '\s+'
    if ($f.Count -ge 3 -and -not $listed.ContainsKey($f[0])) { $listed[$f[0]] = [pscustomobject]@{ Name = $f[0]; Rating = [double]$f[1]; Pattern = $f[2] } }
}
$all = @(Get-ChildItem -Path $enginesDir -Filter *.exe -Recurse -File -ErrorAction SilentlyContinue)
$order = @({ $_.Name -notmatch '64' }, { $_.FullName })
$opps = @()
foreach ($name in ($Opponents -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })) {
    if (-not $listed.ContainsKey($name)) { throw "$name is not in $enginesTxt (names there: $(($listed.Keys | Sort-Object) -join ', '))." }
    $o = $listed[$name]
    $hit = $all | Where-Object { $_.Name -like $o.Pattern } | Sort-Object $order | Select-Object -First 1
    if (-not $hit) {
        $hit = $all | Where-Object { $_.FullName -like ("*" + $o.Pattern) -and $_.Name -notmatch '^(createdump|unins)' } | Sort-Object $order | Select-Object -First 1
    }
    if (-not $hit) { throw "$name ($($o.Pattern)) not found in $enginesDir." }
    $opps += [pscustomobject]@{ Name = $o.Name; Rating = $o.Rating; Exe = $hit.FullName }
    Write-Host ("Opponent: {0} (CCRL Blitz {1}) {2}" -f $o.Name, $o.Rating, $hit.FullName) -ForegroundColor Cyan
}
if (-not $opps) { throw "No opponents given." }

# ---- Wait for any other match or tune on this PC (one at a time) ----
$waited = $false
while (Get-Process -Name fastchess, coach4-spsa, coach4-datagen -ErrorAction SilentlyContinue) {
    if (-not $waited) {
        Write-Host "Another match, tune or self-play run is going on this PC; the gauntlet starts when it ends (checking every minute)." -ForegroundColor Yellow
        $waited = $true
    }
    Start-Sleep -Seconds 60
}
if ($waited) { Write-Host "The PC is free; starting." -ForegroundColor Green }

# ---- Coach, built once for both versions ----
$exe = Join-Path $here "coach4-clocklead.exe"
if (-not $SkipBuild -or -not (Test-Path $exe)) {
    Write-Host "Building Coach with net support and the clock-lead option ..." -ForegroundColor Cyan
    $savedFlags = $env:RUSTFLAGS
    $env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
    Push-Location (Join-Path $repo "coach3")
    try {
        & cargo build --release --locked --bin coach2-uci --features "coach3-corrhist,coach4-nnue,coach3-king-safety" --target-dir (Join-Path $build "target-clocklead")
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    } finally {
        Pop-Location
        $env:RUSTFLAGS = $savedFlags
    }
    Copy-Item -Force (Join-Path $build "target-clocklead\release\coach2-uci.exe") $exe
}
$probe = "uci`nsetoption name EvalFile value $Net`nisready`nquit`n" | & $exe 2>&1 | Out-String
if ($probe -notmatch "option name ClockLeadExtension") { Write-Host $probe; throw "This engine has no ClockLeadExtension option. Run this from the coach4/clock-lead branch." }
if ($probe -notmatch "EvalFile .* loaded") { Write-Host $probe; throw "Coach did not load $Net" }

# ---- The matches: for each opponent, "on" then "off" with the same seed ----
$root = Join-Path $mainPack "matches\gauntlet"
New-Item -ItemType Directory -Force -Path $root | Out-Null
$pairs = [int][math]::Ceiling($GamesPerVersion / (2.0 * $opps.Count))
$versions = @(
    [pscustomobject]@{ Key = "on"; Name = "clocklead-on"; Option = "EvalFile=$Net;ClockLeadExtension=true" },
    [pscustomobject]@{ Key = "off"; Name = "clocklead-off"; Option = "EvalFile=$Net;ClockLeadExtension=false" }
)
function Get-SeedFor([string]$name) {
    # A fixed seed per opponent from its name, the same for "on" and "off".
    $bytes = (New-Object Security.Cryptography.SHA256Managed).ComputeHash([Text.Encoding]::UTF8.GetBytes("gauntlet-$name"))
    return [int](([BitConverter]::ToUInt32($bytes, 0) % 2000000000) + 1)
}
Write-Host ""
$gamesEach = 2 * $pairs
$gamesVersion = 2 * $pairs * $opps.Count
Write-Host ("Gauntlet: {0} opponents, {1} pairs ({2} games) per opponent per version, {3} games per version at {4}." -f $opps.Count, $pairs, $gamesEach, $gamesVersion, $TC) -ForegroundColor Cyan
$runs = @()
foreach ($o in $opps) {
    $seed = Get-SeedFor $o.Name
    foreach ($v in $versions) {
        $tag = "gauntlet_$($v.Key)_vs_$($o.Name)_$netTag"
        $folder = Join-Path $root "$($tag)_$tcTag"
        $runs += [pscustomobject]@{ Opp = $o.Name; Version = $v.Key; Folder = $folder; CoachName = $v.Name }
        $sum = Join-Path $folder "SUMMARY.txt"
        if ((Test-Path $sum) -and ((Get-Content $sum | Select-Object -Index 3) -notmatch '^Not finished') -and
            ((Get-Content $sum | Select-Object -Index 1) -match "^Games: $(2 * $pairs),")) {
            Write-Host "$($v.Name) vs $($o.Name): already played." -ForegroundColor Gray
            continue
        }
        Write-Host ""
        Write-Host "$($v.Name) vs $($o.Name), $(2 * $pairs) games at $TC (book seed $seed)" -ForegroundColor Cyan
        $packArgs = @{
            TC = $TC; CandidateExe = $exe; CandidateName = $v.Name; CandidateOption = $v.Option
            BaselineExe = $o.Exe; BaselineName = $o.Name; BaselineOption = ""
            Tag = $tag; Concurrency = $Concurrency; Pairs = $pairs; Srand = $seed
            FastChess = $FastChess; Book = $Book; OutRoot = $root; Unattended = $true; ClockCheck = $true; BaselineNotCoach = $true
        }
        # As in run_calibration.ps1: a stop inside run_pack is checked from the summary below.
        $ErrorActionPreference = "Continue"
        & (Join-Path $here "run_pack.ps1") @packArgs
        $ErrorActionPreference = "Stop"
        $sumNow = Join-Path $folder "SUMMARY.txt"
        if (-not (Test-Path $sumNow) -or ((Get-Content $sumNow | Select-Object -Index 3) -match '^Not finished')) {
            throw "$($v.Name) vs $($o.Name) did not finish. Run the same line again to resume."
        }
    }
}

# ---- Reading the results ----
# The pair results from fastchess's last "Ptnml(0-2): [a, b, c, d, e]" line
# (the first engine, Coach, scoring 0, 0.5, 1, 1.5 or 2 per opening pair).
function Get-Ptnml([string]$folder) {
    $log = Join-Path $folder "match.log"
    $m = Select-String -Path $log -Pattern 'Ptnml\(0-2\):\s*\[\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+)\s*\]' | Select-Object -Last 1
    if (-not $m) { throw "No Ptnml line in $log" }
    return @(1..5 | ForEach-Object { [double]$m.Matches[0].Groups[$_].Value })
}
# Mean score per game and its variance, from the pair counts.
function Get-PairStats($p) {
    $n = ($p | Measure-Object -Sum).Sum
    $vals = @(0.0, 0.25, 0.5, 0.75, 1.0)
    $mean = 0.0; for ($i = 0; $i -lt 5; $i++) { $mean += $vals[$i] * $p[$i] / $n }
    $var = 0.0; for ($i = 0; $i -lt 5; $i++) { $var += $p[$i] / $n * [math]::Pow($vals[$i] - $mean, 2) }
    return [pscustomobject]@{ Pairs = $n; Score = $mean; VarMean = $var / $n }
}
function Get-Elo([double]$s) {
    $s = [math]::Min(0.999, [math]::Max(0.001, $s))
    return -400.0 * [math]::Log10(1.0 / $s - 1.0)
}
# Coach's own thinking time per game, from the per-move times fastchess
# writes in games.pgn ("{+0.31/14 0.212s}"); book moves carry no time.
function Get-CoachTime([string]$pgn, [string]$coach) {
    $total = 0.0; $games = 0; $timed = 0
    if (-not (Test-Path $pgn)) { return $null }
    $white = ""; $black = ""; $fenSide = "w"; $text = New-Object Text.StringBuilder; $inMoves = $false
    $finish = {
        if ($white -or $black) {
            $coachSide = if ($white -eq $coach) { "w" } elseif ($black -eq $coach) { "b" } else { "" }
            if ($coachSide) {
                $side = $fenSide; $last = ""; $t = 0.0
                foreach ($tok in [regex]::Matches($text.ToString(), '\{[^}]*\}|\S+')) {
                    $v = $tok.Value
                    if ($v.StartsWith("{")) {
                        if ($last -eq $coachSide -and $v -match '(\d+(?:\.\d+)?)s\s*\}$') { $t += [double]::Parse($Matches[1], $inv); $script:timedMoves++ }
                        continue
                    }
                    if ($v -match '^\d+\.(\.\.)?$' -or $v -in @("1-0", "0-1", "1/2-1/2", "*") -or $v.StartsWith('$')) { continue }
                    if ($v -match '^\d+\.+(.+)$') { $v = $Matches[1] }
                    $last = $side
                    $side = if ($side -eq "w") { "b" } else { "w" }
                }
                $script:coachSeconds += $t; $script:coachGames++
            }
        }
    }
    $script:coachSeconds = 0.0; $script:coachGames = 0; $script:timedMoves = 0
    foreach ($line in [IO.File]::ReadLines($pgn)) {
        if ($line -match '^\[Event ') {
            . $finish
            $white = ""; $black = ""; $fenSide = "w"; [void]$text.Clear(); $inMoves = $false
        } elseif ($line -match '^\[White "(.*)"\]') { $white = $Matches[1] }
        elseif ($line -match '^\[Black "(.*)"\]') { $black = $Matches[1] }
        elseif ($line -match '^\[FEN "\S+ ([wb]) ') { $fenSide = $Matches[1] }
        elseif ($line -notmatch '^\[') { [void]$text.Append(" ").Append($line) }
    }
    . $finish
    if (-not $script:coachGames -or -not $script:timedMoves) { return $null }
    return [pscustomobject]@{ Games = $script:coachGames; SecondsPerGame = $script:coachSeconds / $script:coachGames }
}

$lines = @("Coach 4.0 clock-lead gauntlet at $TC, net $(Split-Path -Leaf $Net) (SHA-256 $netSha)",
    "Each version: $(2 * $pairs * $opps.Count) games, $(2 * $pairs) per opponent, the same openings for on and off.", "")
$lines += "Per opponent (Coach's score, Elo from that score, and on minus off):"
$diffs = @()
$onAll = @(0, 0, 0, 0, 0); $offAll = @(0, 0, 0, 0, 0)
$timeOn = @(); $timeOff = @()
foreach ($o in $opps) {
    $on = $runs | Where-Object { $_.Opp -eq $o.Name -and $_.Version -eq "on" }
    $off = $runs | Where-Object { $_.Opp -eq $o.Name -and $_.Version -eq "off" }
    $pOn = Get-Ptnml $on.Folder; $pOff = Get-Ptnml $off.Folder
    for ($i = 0; $i -lt 5; $i++) { $onAll[$i] += $pOn[$i]; $offAll[$i] += $pOff[$i] }
    $sOn = Get-PairStats $pOn; $sOff = Get-PairStats $pOff
    $d = (Get-Elo $sOn.Score) - (Get-Elo $sOff.Score)
    $mid = ($sOn.Score + $sOff.Score) / 2.0
    $slope = 400.0 / ([math]::Log(10) * [math]::Max(0.01, $mid * (1.0 - $mid)))
    $err = 1.96 * $slope * [math]::Sqrt($sOn.VarMean + $sOff.VarMean)
    $diffs += $d
    $lines += [string]::Format($inv, "  {0,-16} on {1:0.0}% ({2:+0;-0} Elo)  off {3:0.0}% ({4:+0;-0} Elo)  on - off {5:+0.0;-0.0} +/- {6:0.0} Elo",
        $o.Name, (100 * $sOn.Score), (Get-Elo $sOn.Score), (100 * $sOff.Score), (Get-Elo $sOff.Score), $d, $err)
    $tOn = Get-CoachTime (Join-Path $on.Folder "games.pgn") "clocklead-on"
    $tOff = Get-CoachTime (Join-Path $off.Folder "games.pgn") "clocklead-off"
    if ($tOn) { $timeOn += $tOn.SecondsPerGame }
    if ($tOff) { $timeOff += $tOff.SecondsPerGame }
}
$sOnAll = Get-PairStats $onAll; $sOffAll = Get-PairStats $offAll
$dAll = (Get-Elo $sOnAll.Score) - (Get-Elo $sOffAll.Score)
$midAll = ($sOnAll.Score + $sOffAll.Score) / 2.0
$slopeAll = 400.0 / ([math]::Log(10) * [math]::Max(0.01, $midAll * (1.0 - $midAll)))
$errAll = 1.96 * $slopeAll * [math]::Sqrt($sOnAll.VarMean + $sOffAll.VarMean)
$lines += ""
$lines += [string]::Format($inv, "Combined: on {0:0.0}%, off {1:0.0}% over the same opponents; on - off {2:+0.0;-0.0} +/- {3:0.0} Elo (95%).",
    (100 * $sOnAll.Score), (100 * $sOffAll.Score), $dAll, $errAll)
$verdict = if ($dAll - $errAll -gt 0) { "ON IS BETTER: the whole 95% range is above zero." }
    elseif ($dAll + $errAll -lt 0) { "ON IS WORSE: the whole 95% range is below zero." }
    else { "NOT SETTLED: the 95% range includes zero." }
$lines += $verdict
if ($timeOn -and $timeOff) {
    $lines += [string]::Format($inv, "Coach's thinking time per game (from games.pgn): on {0:0.0} s, off {1:0.0} s.",
        ($timeOn | Measure-Object -Average).Average, ($timeOff | Measure-Object -Average).Average)
} else { $lines += "Coach's thinking time per game: games.pgn has no move times." }
foreach ($m in $runs) {
    $flag = Get-Content (Join-Path $m.Folder "SUMMARY.txt") | Where-Object { $_ -like "TIME FORFEIT FLAG*" -or $_ -like "Time losses*" }
    foreach ($f in $flag) { if ($f -notmatch ': none') { $lines += "$($m.Version) vs $($m.Opp): $f" } }
}

# ---- Probe: how often clock-lead extends, from Telemetry ----
if ($ProbeGames -gt 0) {
    $strong = $opps | Sort-Object Rating -Descending | Select-Object -First 1
    $probeDir = Join-Path $root "probe_on_vs_$($strong.Name)_$($netTag)_$tcTag"
    New-Item -ItemType Directory -Force -Path $probeDir | Out-Null
    $probeLog = Join-Path $probeDir "probe.log"
    if (-not (Test-Path (Join-Path $probeDir "DONE.txt"))) {
        Write-Host ""
        Write-Host "Probe: clocklead-on with Telemetry against $($strong.Name), $ProbeGames games, to count the extensions." -ForegroundColor Cyan
        if (Test-Path $probeLog) { Remove-Item -Force $probeLog }
        $probeArgs = @(
            "-engine", "cmd=$exe", "name=clocklead-on", "option.EvalFile=$Net", "option.ClockLeadExtension=true", "option.Telemetry=true", "option.OpeningVariety=false",
            "-engine", "cmd=$($strong.Exe)", "name=$($strong.Name)",
            "-each", "proto=uci", "tc=$TC", "option.Hash=16",
            "-openings", "file=$Book", "format=pgn", "order=random", "-srand", "$(Get-SeedFor 'probe')",
            "-games", "2", "-repeat", "-rounds", "$([int][math]::Ceiling($ProbeGames / 2))", "-concurrency", "$Concurrency",
            "-pgnout", "file=$(Join-Path $probeDir 'games.pgn')",
            "-log", "file=$probeLog", "level=trace", "engine=true")
        Push-Location $probeDir
        try { & $FastChess @probeArgs | Set-Content (Join-Path $probeDir "fastchess-output.txt") } finally { Pop-Location }
        Set-Content -Path (Join-Path $probeDir "DONE.txt") -Value (Get-Date -Format "yyyy-MM-dd HH:mm")
    }
    $moves = 0; $extended = 0; $extensions = 0
    $probeHits = if (Test-Path $probeLog) { @(Select-String -Path $probeLog -Pattern 'info string clocklead extensions (\d+)') } else { @() }
    foreach ($m in $probeHits) {
        $moves++
        $n = [int]$m.Matches[0].Groups[1].Value
        if ($n -gt 0) { $extended++; $extensions += $n }
    }
    if ($moves) {
        $lines += [string]::Format($inv, "Probe ({0} games vs {1}): clock-lead extended on {2} of {3} timed moves ({4:0.0}%), {5} extensions in all.",
            $ProbeGames, $strong.Name, $extended, $moves, (100.0 * $extended / $moves), $extensions)
    } else {
        $lines += "Probe: no 'info string clocklead' lines in $probeLog, so the extensions could not be counted."
    }
}

$results = Join-Path $root "GAUNTLET-RESULTS-$tcTag.txt"
Set-Content -Path $results -Value $lines
Write-Host ""
$lines | ForEach-Object { Write-Host $_ -ForegroundColor Yellow }
Write-Host "Saved: $results" -ForegroundColor Cyan

# ---- The Elo history (the pack checkout's log, written by this branch's script) ----
try {
    & (Join-Path $here "elo_history.ps1") -HistoryDir (Join-Path $mainPack "history") -AddRow -Id "gauntlet_clocklead_$($netTag)_$tcTag" -Kind "option: clock-lead (gauntlet)" `
        -What "ClockLeadExtension on" -Baseline "ClockLeadExtension off, vs $(($opps | ForEach-Object { $_.Name }) -join ', ')" -TC $TC `
        -Games "$(2 * $pairs * $opps.Count) per version" `
        -Score ([string]::Format($inv, "on {0:0.0}%, off {1:0.0}%", (100 * $sOnAll.Score), (100 * $sOffAll.Score))) `
        -EloText ([string]::Format($inv, "{0:+0.0;-0.0} +/- {1:0.0}", $dAll, $errAll)) -Verdict $verdict `
        -Status $(if ($dAll - $errAll -gt 0) { "passed (not yet kept)" } elseif ($dAll + $errAll -lt 0) { "dropped" } else { "undecided" }) `
        -Note "net $(Split-Path -Leaf $Net); results in pack\matches\gauntlet" -Quiet
    Write-Host "Logged in the Elo history." -ForegroundColor Cyan
} catch { Write-Host "The Elo history was not updated: $($_.Exception.Message)" -ForegroundColor Yellow }
