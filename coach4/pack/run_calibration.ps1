<#
Coach 4.0 calibration: Coach with its best net against open-source engines
with published CCRL Blitz ratings, to estimate a CCRL-like rating.

Opponents are listed in engines.txt (name, CCRL Blitz rating, the exe's file
name pattern, and "optional" for the strong ones). Put each engine's Windows
exe in coach4\engines (sub-folders are fine). Opponents play weakest first.
Once Coach scores under 10% against one, the stronger ones are skipped; an
optional one plays only if Coach scored over 50% against the one before it. Every engine plays 1 thread, Hash 16, the 8moves_v3 book in random
order, each opening with both colours, a fixed number of games per opponent.

Run: RUN_CALIBRATION.cmd (10+0.1, about 30 minutes) or RUN_CALIBRATION_60s.cmd
(60+0.6, about 3 hours), 18 games at once. No questions; run it again to resume.
Options: -TC 10+0.1  -Games 200  -Concurrency 18  -Net <quantised.bin>
         -FastChess <path>  -Book <path>  -SkipBuild

The net: -Net if given, else the newest of trainer\overnight\BEST_NET.txt and
pack\BEST_NET.txt. Results: calibration\CALIBRATION-RESULTS-10p01.txt here
(or -60p06 for the long run).

Limits: CCRL Blitz is 2 minutes + 1 second on CCRL's reference hardware;
this runs on this PC at a faster control, and engines scale differently with
time, so treat the result as an estimate within the error shown and about
50 to 100 Elo either way for those differences.
#>
param(
    [string]$TC = "10+0.1",
    [int]$Games = 200,
    [int]$Concurrency = 18,
    [string]$Net = "",
    [string]$FastChess = "",
    [string]$Book = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $here "..\..")).Path
$work = Join-Path $here "calibration"
$enginesDir = Join-Path $repo "coach4\engines"
$build = Join-Path $here "build"
New-Item -ItemType Directory -Force -Path $work, $build | Out-Null
$inv = [Globalization.CultureInfo]::InvariantCulture
$tcTag = $TC.Replace("+", "p").Replace(".", "")
Start-Transcript -Path (Join-Path $work ("calibration-$tcTag-" + (Get-Date -Format "yyyyMMdd-HHmmss") + ".log")) | Out-Null

# ---- The net ----
if (-not $Net) {
    $choices = @()
    foreach ($f in @((Join-Path $repo "coach4\trainer\overnight\BEST_NET.txt"), (Join-Path $here "BEST_NET.txt"))) {
        if (Test-Path $f) {
            $p = (Get-Content $f | Select-Object -First 1).Trim()
            if (Test-Path $p -PathType Leaf) { $choices += [pscustomobject]@{ Path = $p; Time = (Get-Item $f).LastWriteTime } }
        }
    }
    if (-not $choices) { throw "No BEST_NET.txt found; run with -Net <quantised.bin>." }
    $Net = ($choices | Sort-Object Time -Descending | Select-Object -First 1).Path
}
$Net = (Resolve-Path $Net).Path
$netSha = (Get-FileHash -Algorithm SHA256 $Net).Hash.ToLower()
Write-Host "Net: $Net (SHA-256 $netSha)" -ForegroundColor Cyan

# ---- Opponents ----
$opponents = @()
foreach ($raw in Get-Content (Join-Path $here "engines.txt")) {
    $line = ($raw -replace '#.*$', '').Trim()
    if (-not $line) { continue }
    $f = $line -split '\s+'
    $opponents += [pscustomobject]@{ Name = $f[0]; Rating = [double]$f[1]; Pattern = $f[2]
        Optional = ($f.Count -ge 4 -and $f[3] -eq "optional") }
}
# One entry per name (a repeated line in engines.txt is ignored).
$opponents = @($opponents | Group-Object Name | ForEach-Object { $_.Group[0] } | Sort-Object Rating)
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

$missing = @()
foreach ($o in $opponents) {
    # The pattern is matched against the file name first, then against the
    # whole path (for zips whose exe has no version in its name).
    $all = @(Get-ChildItem -Path $enginesDir -Filter *.exe -Recurse -File -ErrorAction SilentlyContinue)
    # With several Windows builds in one folder, prefer a 64-bit one.
    $order = @({ $_.Name -notmatch '64' }, { $_.FullName })
    $hit = $all | Where-Object { $_.Name -like $o.Pattern } | Sort-Object $order | Select-Object -First 1
    if (-not $hit) {
        $hit = $all | Where-Object { $_.FullName -like ("*" + $o.Pattern) -and $_.Name -notmatch '^(createdump|unins)' } |
            Sort-Object $order | Select-Object -First 1
    }
    if ($hit) { $o | Add-Member -NotePropertyName Exe -NotePropertyValue $hit.FullName }
    elseif (-not $o.Optional) { $missing += "$($o.Name) ($($o.Pattern))" }
}
if ($missing) {
    Write-Host "Missing from ${enginesDir}:" -ForegroundColor Red
    $missing | ForEach-Object { Write-Host "  $_" -ForegroundColor Red }
    Write-Host "Unzip each zip into its own folder named like the zip (Extract All does this)," -ForegroundColor Yellow
    Write-Host "and put single .exe downloads straight into the engines folder. See engines.txt." -ForegroundColor Yellow
    throw "Calibration engines missing."
}

# ---- Coach, built on its own so it never touches a running pack's exe ----
$coach = Join-Path $work "coach4-calib.exe"
if (-not $SkipBuild -or -not (Test-Path $coach)) {
    Write-Host "Building Coach with net support ..." -ForegroundColor Cyan
    $saved = $env:RUSTFLAGS
    $env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
    Push-Location (Join-Path $repo "coach3")
    try {
        & cargo build --release --locked --bin coach2-uci --features "coach3-corrhist,coach4-nnue" --target-dir (Join-Path $build "target-calib")
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    } finally {
        Pop-Location
        $env:RUSTFLAGS = $saved
    }
    Copy-Item -Force (Join-Path $build "target-calib\release\coach2-uci.exe") $coach
}
$probe = "uci`nsetoption name EvalFile value $Net`nisready`nquit`n" | & $coach 2>&1 | Out-String
if ($probe -notmatch "EvalFile .* loaded") { Write-Host $probe; throw "Coach did not load $Net" }

# Each opponent must answer uci. Sends uci, waits for uciok (as a GUI does),
# then quits; gives up after 15 seconds. Some engines (Blunder 7.x) switch to
# a new input reader after "uci", so commands sent all at once get lost.
function Test-Uci([string]$exe) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $exe
    $psi.WorkingDirectory = Split-Path -Parent $exe
    $psi.UseShellExecute = $false
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.CreateNoWindow = $true
    $p = [System.Diagnostics.Process]::Start($psi)
    $lines = @()
    $ok = $false
    try {
        $p.StandardInput.Write("uci`n")
        $p.StandardInput.Flush()
        $deadline = (Get-Date).AddSeconds(15)
        $task = $null
        while ((Get-Date) -lt $deadline) {
            if (-not $task) { $task = $p.StandardOutput.ReadLineAsync() }
            if (-not $task.Wait(200)) { continue }
            $line = $task.Result
            $task = $null
            if ($null -eq $line) { break }
            $lines += $line
            if ($line -match '^\s*uciok') { $ok = $true; break }
        }
        if ($ok) {
            $p.StandardInput.Write("isready`nquit`n")
            $p.StandardInput.Flush()
        }
        $p.StandardInput.Close()
        if (-not $p.WaitForExit(5000)) { $p.Kill() }
    } catch {
        try { $p.Kill() } catch { }
    }
    return [pscustomobject]@{ Ok = $ok; Output = ($lines -join "`n") }
}
foreach ($o in $opponents) {
    if (-not $o.Exe) { Write-Host "$($o.Name): not in coach4\engines (optional, skipped)" -ForegroundColor Gray; continue }
    Write-Host "$($o.Name): checking $($o.Exe) ..."
    $probe = Test-Uci $o.Exe
    if (-not $probe.Ok) {
        Write-Host $probe.Output
        throw "$($o.Name) ($($o.Exe)) did not answer uci within 15 seconds. Run it by hand, type uci, and check for uciok; or put # before its line in engines.txt."
    }
    Write-Host "$($o.Name): $($o.Exe)" -ForegroundColor Green
}

# ---- Matches ----
$matchRoot = Join-Path $work "matches"
$netTag = $netSha.Substring(0, 8)
function Get-Score([string]$name) {
    $summary = Join-Path $matchRoot ("calib_$($netTag)_vs_$($name)_$tcTag\SUMMARY.txt")
    if (-not (Test-Path $summary)) { return $null }
    $s = Get-Content $summary
    if ($s[1] -match 'Games: (\d+), .* score ([\d.]+)%') {
        return [pscustomobject]@{ Games = [int]$Matches[1]; Score = [double]::Parse($Matches[2], $inv) / 100.0 }
    }
    return $null
}
$previous = $null
$skipped = @()
foreach ($o in $opponents) {
    if ($previous -and $previous.Score -lt 0.10) {
        $skipped += "$($o.Name): skipped, Coach scored under 10% against $($previous.Name)"
        continue
    }
    if ($o.Optional -and -not ($previous -and $previous.Score -gt 0.50)) {
        $skipped += "$($o.Name): skipped (optional), Coach did not score over 50% against the one before"
        continue
    }
    if (-not $o.Exe) { $skipped += "$($o.Name): skipped, not in coach4\engines"; continue }
    $tag = "calib_$($netTag)_vs_$($o.Name)"
    $done = Get-Score $o.Name
    if ($done -and $done.Games -ge $Games) {
        Write-Host "$($o.Name): already played." -ForegroundColor Gray
        $previous = [pscustomobject]@{ Name = $o.Name; Score = $done.Score }
        continue
    }
    Write-Host ""
    Write-Host "Coach against $($o.Name) (CCRL Blitz $($o.Rating)), $Games games at $TC" -ForegroundColor Cyan
    $packArgs = @{
        TC = $TC; CandidateExe = $coach; CandidateName = "coach4-$netTag"; CandidateOption = "EvalFile=$Net"
        BaselineExe = $o.Exe; BaselineName = $o.Name; BaselineOption = ""
        Tag = $tag; Concurrency = $Concurrency; Pairs = [int][math]::Ceiling($Games / 2)
        FastChess = $FastChess; Book = $Book; OutRoot = $matchRoot; Unattended = $true; ClockCheck = $true; BaselineNotCoach = $true
    }
    $ErrorActionPreference = "Continue"
    & (Join-Path $here "run_pack.ps1") @packArgs
    $ErrorActionPreference = "Stop"
    $done = Get-Score $o.Name
    if (-not $done -or $done.Games -lt $Games) {
        $skipped += "$($o.Name): match did not finish; run again to resume"
        break
    }
    $previous = [pscustomobject]@{ Name = $o.Name; Score = $done.Score }
}

# ---- Rating estimate ----
# Each opponent: Elo difference from the score. Together: the rating R that
# makes Coach's expected score over all games equal its actual score
# (maximum likelihood under the logistic Elo model), with a 95% interval
# from the curvature at R (ignores draws, so it is a little wide).
function Expected([double]$diff) { 1.0 / (1.0 + [math]::Pow(10, -$diff / 400.0)) }
$rows = @()
foreach ($o in $opponents) {
    $summary = Join-Path $matchRoot ("calib_$($netTag)_vs_$($o.Name)_$tcTag\SUMMARY.txt")
    if (-not (Test-Path $summary)) { continue }
    $s = Get-Content $summary
    if ($s[1] -notmatch 'Games: (\d+), .* score ([\d.]+)%') { continue }
    $n = [int]$Matches[1]
    $score = [double]::Parse($Matches[2], $inv) / 100.0
    # A match that stopped early is left out of the estimate (listed below).
    if ($n -lt $Games) {
        $skipped += "$($o.Name): only $n of $Games games played, left out of the estimate"
        continue
    }
    # Scores above 97% or below 3% are left out: they say little about the
    # rating and one broken match would swing the estimate.
    if ($score -gt 0.97 -or $score -lt 0.03) {
        $skipped += "$($o.Name): {0:0.0}% is too one-sided to rate from, left out of the estimate" -f (100 * $score)
        continue
    }
    # So is one where the opponent lost games by an illegal move, a crash or
    # a stall, or on time in over 2% of games: fastchess gives Coach those
    # games, which would inflate the estimate.
    $losses = Get-PgnLosses (Join-Path (Split-Path -Parent $summary) "games.pgn")
    if ($losses.Contains($o.Name)) {
        $l = $losses[$o.Name]
        if ($l[1] -gt 0 -or $l[2] -gt 0 -or $l[0] -gt [math]::Max(2, 0.02 * $n)) {
            $skipped += "$($o.Name): lost $($l[0]) on time, $($l[1]) by a crash or stall, $($l[2]) by an illegal move; left out of the estimate"
            continue
        }
    }
    $clamped = [math]::Min([math]::Max($score, 0.5 / $n), 1 - 0.5 / $n)
    $diff = -400.0 * [math]::Log10(1.0 / $clamped - 1.0)
    $se = 400.0 / [math]::Log(10) / [math]::Sqrt($n * $clamped * (1 - $clamped))
    $rows += [pscustomobject]@{ Opponent = $o.Name; CCRL = $o.Rating; Games = $n; Score = $score
        Diff = $diff; Err = 1.96 * $se; Estimate = $o.Rating + $diff }
}
$lines = @(
    "Coach 4.0 calibration, $(Get-Date -Format 'yyyy-MM-dd HH:mm')",
    "Net: $Net",
    "SHA-256: $netSha",
    "Control: $TC, 1 thread, Hash 16, 8moves_v3, $Games games per opponent, this PC.",
    "Ratings: CCRL Blitz (2'+1""), as listed in engines.txt.",
    ""
)
if ($rows) {
    $lines += ($rows | Format-Table -AutoSize Opponent, CCRL, Games,
        @{ n = "Score"; e = { "{0:0.0}%" -f (100 * $_.Score) } },
        @{ n = "Elo diff"; e = { "{0:+0;-0} +/- {1:0}" -f $_.Diff, $_.Err } },
        @{ n = "Coach rating"; e = { "{0:0}" -f $_.Estimate } } | Out-String -Width 160).TrimEnd()
    # Solve sum n_i (E(R - r_i) - s_i) = 0 by bisection.
    $total = ($rows | Measure-Object -Property Games -Sum).Sum
    $points = ($rows | ForEach-Object { $_.Games * $_.Score } | Measure-Object -Sum).Sum
    $lo = 1000.0; $hi = 4500.0
    for ($k = 0; $k -lt 60; $k++) {
        $mid = ($lo + $hi) / 2
        $exp = ($rows | ForEach-Object { $_.Games * (Expected ($mid - $_.CCRL)) } | Measure-Object -Sum).Sum
        if ($exp -lt $points) { $lo = $mid } else { $hi = $mid }
    }
    $r = ($lo + $hi) / 2
    $info = ($rows | ForEach-Object { $p = Expected ($r - $_.CCRL); $_.Games * $p * (1 - $p) } | Measure-Object -Sum).Sum
    $err = 1.96 * 400.0 / [math]::Log(10) / [math]::Sqrt([math]::Max($info, 1e-9))
    $lines += ""
    $lines += ("Combined estimate: {0:0} +/- {1:0} (95%), from {2} games." -f $r, $err, $total)
    $far = $rows | Where-Object { $_.Score -gt 0.9 -or $_.Score -lt 0.1 }
    if ($far) {
        $lines += "Scores above 90% or below 10% say little: add an opponent nearer Coach's level to engines.txt."
    }
    if ($skipped) { $lines += ""; $lines += ($skipped | Select-Object -Unique) }
    $lost = @()
    foreach ($row in $rows) {
        $pgn = Join-Path $matchRoot ("calib_$($netTag)_vs_$($row.Opponent)_$tcTag\games.pgn")
        $l = Get-PgnLosses $pgn
        foreach ($who in $l.Keys) {
            $lost += "$($row.Opponent) match, $($who): $($l[$who][0]) on time, $($l[$who][1]) crashed or stalled, $($l[$who][2]) illegal"
        }
    }
    $lines += ""
    if ($lost) { $lines += "Games lost on time, by a crash or by an illegal move:"; $lines += $lost }
    else { $lines += "No games lost on time, by a crash or by an illegal move in these matches." }
    $lines += "Limits: different hardware and a faster control than CCRL; engines scale differently"
    $lines += "with time, so allow about 50 to 100 Elo either way beyond the error above."
} else {
    $lines += "No finished matches yet."
    if ($skipped) { $lines += ($skipped | Select-Object -Unique) }
}
$results = Join-Path $work "CALIBRATION-RESULTS-$tcTag.txt"
Set-Content -Path $results -Value $lines
Write-Host ""
$lines | ForEach-Object { Write-Host $_ -ForegroundColor Yellow }
Write-Host "Saved to $results"
if ($rows) {
    try {
        & (Join-Path $here "elo_history.ps1") -Calibration -Net $Net -Rating ("{0:0}" -f $r) -ErrorMargin ("{0:0}" -f $err) `
            -Games "$total" -TC $TC -Note "from $(@($rows).Count) opponents; allow 50 to 100 more either way"
    } catch { Write-Host "The Elo history was not updated: $($_.Exception.Message)" -ForegroundColor Yellow }
}
Stop-Transcript | Out-Null
