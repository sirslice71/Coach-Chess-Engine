<#
Coach dashboard updater. Reads Coach's files on this PC and writes data.js
next to dashboard.html, which the page reads every 5 seconds.

It only reads. It never starts, stops or changes a match, a tune, a
calibration or a training run, and it never pulls or switches branches. It
runs at Idle priority and reads only the end of each log, so it cannot slow
the matches down.

What it reads (under -Repo, the folder you run Coach's packs from):
  coach4\pack\BEST_NET.txt and coach4\trainer\overnight\BEST_NET.txt
  coach4\pack\history\ELO-HISTORY.csv (or elo-history-seed.csv before the
    first logged match)
  coach4\pack\matches\*, coach4\pack\calibration\matches\*,
    coach4\trainer\overnight\matches\* (SUMMARY.txt, settings.txt and the
    end of match.log for live scores)
  coach4\pack\calibration\CALIBRATION-RESULTS-*.txt
  coach4\pack\search-tune\run-*\ (TUNE-RESULTS.txt, history.csv, config.txt)
  coach4\trainer\overnight\logs\*-train.log, coach4\trainer\windows\queue.txt
    and OVERNIGHT-RESULTS.txt
  the running processes (fastchess, Coach engines, the trainer, the tuner)
  the branch and last commit of -Repo
  ai-status.json: what each AI is working on. Every few minutes the updater
    runs "git fetch origin coach4/dashboard" in the dashboard's own folder and
    reads the file from that branch, so it stays current without a pull. A
    fetch changes no files in any folder.

Run (normally from START_DASHBOARD.cmd):
  powershell -NoProfile -ExecutionPolicy Bypass -File update_dashboard.ps1 -Repo G:\coach4
Options: -Interval 15 (seconds between updates)  -Once (one update, then stop)
         -StopOthers (first stop any other dashboard updater, e.g. an old one
         still running; START_DASHBOARD.cmd does this)
         -FetchMinutes 0.25 (how often to fetch ai-status.json and check for a
          newer dashboard on GitHub; 0 = never)
         -StatusBranch coach4/dashboard  -Out <folder for data.js>
         -Data G:\nnue-data (where Codex's self-play writes selfplay\run-*)
#>
param(
    [string]$Repo = "",
    [int]$Interval = 15,
    [switch]$Once,
    [double]$FetchMinutes = 0.25,
    [string]$StatusBranch = "coach4/dashboard",
    [string]$Out = "",
    [switch]$Timing,
    [switch]$StopOthers,
    [string]$LoopStatus = $env:COACH_LOOP_STATUS,
    [string]$Data = "G:\nnue-data"
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$selfRepo = [IO.Path]::GetFullPath([IO.Path]::Combine($here, "..", ".."))
if (-not $Repo) { $Repo = $selfRepo }
$Repo = [IO.Path]::GetFullPath($Repo)
if (-not $Out) { $Out = $here }
if (!$LoopStatus) { $LoopStatus = [IO.Path]::Combine($Data,"coach4-loop","loop-status.json") }
if ($Interval -gt 15) { $Interval = 15 }
if ($Interval -lt 10) { $Interval = 10 }

# Idle priority: matches and training always come first.
try { (Get-Process -Id $PID).PriorityClass = [Diagnostics.ProcessPriorityClass]::Idle } catch { }

function P {
    # Joins path parts on any OS (Windows PowerShell 5.1's Join-Path takes two).
    $p = $args[0]
    for ($i = 1; $i -lt $args.Count; $i++) { $p = [IO.Path]::Combine($p, $args[$i]) }
    return $p
}

. (P $here "selfplay_common.ps1")
if ($Out -and (Test-ProtectedData $Out)) { throw "Dashboard output must be outside the data tree" }
. (P $here "pc_health.ps1")
. (P $here "loop_status.ps1")
. (P $here "lc0_status.ps1")
$pack = P $Repo "coach4" "pack"
$overnight = P $Repo "coach4" "trainer" "overnight"
$trainerWin = P $Repo "coach4" "trainer" "windows"
$inv = [Globalization.CultureInfo]::InvariantCulture
$script:errors = @()
$script:cache = @{}
$script:gitCache = $null
$script:gitTime = [datetime]::MinValue
$script:aiCache = $null
$script:aiTime = [datetime]::MinValue

function Note-Error([string]$part, $err) {
    $script:errors += ("{0}: {1}" -f $part, $err.Exception.Message)
}

function Iso($t) { return $t.ToString("yyyy-MM-ddTHH:mm:ss", $inv) }

# Files are read with a stream that lets fastchess and the tuner keep writing,
# and give plain strings: Windows PowerShell 5.1's Get-Content tags each line
# with its drive and provider, which ConvertTo-Json would then write out.
function Read-Text([string]$file, [long]$lastBytes = 0) {
    $fs = New-Object IO.FileStream($file, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
    try {
        if ($lastBytes -gt 0 -and $fs.Length -gt $lastBytes) { $fs.Seek(-$lastBytes, [IO.SeekOrigin]::End) | Out-Null }
        $sr = New-Object IO.StreamReader($fs, [Text.Encoding]::UTF8, $true)
        $text = $sr.ReadToEnd()
    } finally { $fs.Dispose() }
    $lines = $text -split "\r?\n"
    if ($lines.Count -and $lines[$lines.Count - 1] -eq "") { $lines = $lines[0..($lines.Count - 2)] }
    if ($lastBytes -gt 0 -and $fs.Length -gt $lastBytes -and $lines.Count -gt 1) { $lines = $lines[1..($lines.Count - 1)] }
    return $lines
}

function Read-Tail([string]$file, [int]$count) {
    $lines = @(Read-Text $file 32768)
    if ($lines.Count -gt $count) { $lines = $lines[($lines.Count - $count)..($lines.Count - 1)] }
    return $lines
}

function Read-Lines([string]$file) {
    # Reads a small text file once and again only when it changes.
    $item = Get-Item -LiteralPath $file
    $key = $item.FullName
    $stamp = $item.LastWriteTimeUtc.Ticks.ToString() + ":" + $item.Length
    if ($script:cache.ContainsKey($key) -and $script:cache[$key].Stamp -eq $stamp) { return $script:cache[$key].Lines }
    $lines = @(Read-Text $file)
    $script:cache[$key] = @{ Stamp = $stamp; Lines = $lines }
    return $lines
}

function Parse-Number([string]$s) {
    return [double]::Parse($s, $inv)
}

# ---------- Best net ----------
function Get-BestNet {
    $choices = @()
    foreach ($f in @((P $overnight "BEST_NET.txt"), (P $pack "BEST_NET.txt"))) {
        if (-not (Test-Path -LiteralPath $f)) { continue }
        $lines = @(Read-Lines $f)
        if (-not $lines -or -not $lines[0]) { continue }
        $path = $lines[0].Trim().Trim('"').TrimStart([char]0xFEFF)
        $sha = ""; $from = ""; $note = ""
        foreach ($l in $lines | Select-Object -Skip 1) {
            if ($l -match '^SHA-256:\s*(\S+)') { $sha = $Matches[1] }
            elseif ($l -match '^From:\s*(.+)$') { $from = $Matches[1].Trim() }
            elseif ($l.Trim()) { $note = $l.Trim() }
        }
        $item = Get-Item -LiteralPath $f
        $choices += [pscustomobject]@{
            name = [IO.Path]::GetFileName(($path -replace '\\', '/'))
            path = $path; sha256 = $sha; from = $from; note = $note
            file = $f; set = (Iso $item.LastWriteTime); time = $item.LastWriteTime
            exists = [bool](Test-Path -LiteralPath $path)
        }
    }
    if (-not $choices) { return $null }
    $best = $choices | Sort-Object time -Descending | Select-Object -First 1
    return ($best | Select-Object name, path, sha256, from, note, file, set, exists)
}

# ---------- Elo history ----------
function Get-History {
    $histDir = P $pack "history"
    $csv = P $histDir "ELO-HISTORY.csv"
    $seed = P $pack "elo-history-seed.csv"
    $seedName = "elo-history-seed.csv"
    # A branch without the Elo history log (e.g. coach4/search-tune): use the
    # seed that ships with the dashboard, so the known results still show.
    if (-not (Test-Path -LiteralPath $seed)) {
        $seed = P $selfRepo "coach4" "pack" "elo-history-seed.csv"
        $seedName = "the dashboard's copy of elo-history-seed.csv (this branch has no Elo history log yet)"
    }
    $rows = @()
    $source = ""
    if (Test-Path -LiteralPath $csv) { $rows = @(Import-Csv -LiteralPath $csv); $source = "ELO-HISTORY.csv" }
    if (Test-Path -LiteralPath $seed) {
        $have = @{}
        foreach ($r in $rows) { $have[$r.Id] = $true }
        $added = 0
        $byId = @{}
        foreach ($r in $rows) { $byId[$r.Id] = $r }
        foreach ($s in Import-Csv -LiteralPath $seed) {
            if (-not $have.ContainsKey($s.Id)) { $rows += $s; $added++; continue }
            # The same match found by -Scan: a decision in the seed (kept by hand,
            # dropped) wins over a scanned "undecided", as elo_history.ps1 keeps decisions.
            $r = $byId[$s.Id]
            if ($s.Status -match '^(kept|dropped|merged|parked)' -and $r.Status -notmatch '^(kept|dropped|merged|parked)') {
                $r.Status = $s.Status
                if ($s.Note -and -not $r.Note) { $r.Note = $s.Note }
            }
        }
        if ($added) { $source = if ($source) { "$source + seed" } else { $seedName } }
    }
    $out = @()
    foreach ($r in $rows) {
        $out += [pscustomobject]@{
            id = $r.Id; date = $r.Date; kind = $r.Kind; what = $r.What; baseline = $r.Baseline
            tc = $r.TC; games = $r.Games; score = $r.Score; elo = $r.Elo; verdict = $r.Verdict
            status = $r.Status; note = $r.Note
        }
    }
    return @{ source = $source; rows = $out }
}

# ---------- Matches ----------
function Get-MatchKind([string]$id, [string]$root) {
    if ($root -eq "gauntlet") { return "option: clock-lead (gauntlet match)" }
    if ($id -like "tune_*") { return "tune check" }
    if ($id -like "clocklead_*") { return "option: clock-lead" }
    if ($id -like "calib_*") { return "calibration match" }
    if ($id -like "net_*_vs_*") { return "net vs net" }
    if ($root -eq "overnight") { return "net vs best (overnight)" }
    if ($id -match 'nnue|310|300') { return "net vs release" }
    return "pack"
}

function Read-LiveBlock([string[]]$tail) {
    # The last results block fastchess printed (every 10 games).
    $live = [ordered]@{}
    for ($i = $tail.Count - 1; $i -ge 0; $i--) {
        $l = $tail[$i]
        if (-not $live.Contains("games") -and $l -match 'Games:\s*(\d+),\s*Wins:\s*(\d+),\s*Losses:\s*(\d+),\s*Draws:\s*(\d+),\s*Points:\s*([\d.]+)\s*\(([\d.]+)\s*%\)') {
            $live.games = [int]$Matches[1]; $live.wins = [int]$Matches[2]; $live.losses = [int]$Matches[3]
            $live.draws = [int]$Matches[4]; $live.score = Parse-Number $Matches[6]
        }
        elseif (-not $live.Contains("elo") -and $l -match '^\s*Elo:\s*(-?[\d.]+|inf|-inf|nan)\s*\+/-\s*([\d.]+|inf|nan)') {
            $live.elo = $Matches[1]; $live.eloError = $Matches[2]
        }
        elseif (-not $live.Contains("llr") -and $l -match 'LLR:\s*(-?[\d.]+)\s*\((-?[\d.]+)%\)\s*\((-?[\d.]+),\s*(-?[\d.]+)\)') {
            $live.llr = Parse-Number $Matches[1]; $live.llrLow = Parse-Number $Matches[3]; $live.llrHigh = Parse-Number $Matches[4]
        }
        elseif (-not $live.Contains("los") -and $l -match 'LOS:\s*([\d.]+)\s*%') { $live.los = Parse-Number $Matches[1] }
        elseif (-not $live.Contains("players") -and $l -match '^Results of (.+?) vs (.+?) \(') { $live.players = "$($Matches[1]) vs $($Matches[2])" }
        if ($live.Contains("games") -and $live.Contains("elo") -and $live.Contains("players")) { break }
    }
    return $live
}

function Get-Matches {
    $roots = @(
        @{ Label = "pack"; Dir = (P $pack "matches") },
        @{ Label = "calibration"; Dir = (P $pack "calibration" "matches") },
        @{ Label = "overnight"; Dir = (P $overnight "matches") }
    )
    $all = @()
    $now = Get-Date
    foreach ($r in $roots) {
        if (-not (Test-Path -LiteralPath $r.Dir)) { continue }
        foreach ($d in Get-ChildItem -LiteralPath $r.Dir -Directory -ErrorAction SilentlyContinue) {
            if ($d.Name -match '-old-\d{8}-\d{6}$' -or $d.Name -eq "clock-check") { continue }
            # The clock-lead gauntlet keeps its matches one folder down
            # (pack\matches\gauntlet\<match>); the folder itself is no match.
            if ($r.Label -eq "pack" -and $d.Name -eq "gauntlet") {
                foreach ($g in Get-ChildItem -LiteralPath $d.FullName -Directory -ErrorAction SilentlyContinue) {
                    if ($g.Name -like "probe_*" -or $g.Name -match '-old-\d{8}-\d{6}$') { continue }
                    $all += New-MatchEntry "gauntlet" $g
                }
                continue
            }
            $all += New-MatchEntry $r.Label $d
        }
    }
    $recent = @($all | Sort-Object Last -Descending | Select-Object -First 30)
    # Every gauntlet match counts toward its gauntlet's row, so keep them all.
    $recent += @($all | Where-Object { $_.Root -eq "gauntlet" -and $recent -notcontains $_ })
    $out = @()
    foreach ($m in $recent) { $out += Get-MatchInfo $m }
    $out += @(Get-GauntletRows $out)
    return ,@($out | Sort-Object { $_.updated } -Descending)
}
function New-MatchEntry([string]$root, $d) {
            $log = P $d.FullName "match.log"
            $sum = P $d.FullName "SUMMARY.txt"
            $settings = P $d.FullName "settings.txt"
            $logItem = if (Test-Path -LiteralPath $log) { Get-Item -LiteralPath $log } else { $null }
            $sumItem = if (Test-Path -LiteralPath $sum) { Get-Item -LiteralPath $sum } else { $null }
            $last = [datetime]::MinValue
            if ($logItem -and $logItem.LastWriteTime -gt $last) { $last = $logItem.LastWriteTime }
            if ($sumItem -and $sumItem.LastWriteTime -gt $last) { $last = $sumItem.LastWriteTime }
            if ($last -eq [datetime]::MinValue) { $last = $d.LastWriteTime }
            return [pscustomobject]@{ Root = $root; Dir = $d; Log = $logItem; Sum = $sumItem; Settings = $settings; Last = $last }
}
function Get-MatchInfo($m) {
        $id = $m.Dir.Name
        $verdict = ""; $title = ""; $finished = $false; $problems = ""; $timeFlag = ""
        if ($m.Sum) {
            $s = @(Read-Lines $m.Sum.FullName)
            if ($s.Count -ge 4) {
                $title = $s[0]; $verdict = $s[3]
                $finished = -not ($verdict -match '^Not finished')
                if ($s.Count -ge 5) { $problems = $s[4] }
                # run_pack.ps1 adds a red line when Coach lost games on time.
                foreach ($l in $s) { if ($l -like "TIME FORFEIT FLAG*") { $timeFlag = $l } }
            }
        }
        $pairs = 0; $tc = ""; $sprt = ""
        if (Test-Path -LiteralPath $m.Settings) {
            foreach ($l in @(Read-Lines $m.Settings)) {
                if ($l -match '^pairs:\s*(\d+)') { $pairs = [int]$Matches[1] }
                elseif ($l -match '^tc:\s*(\S+)') { $tc = $Matches[1] }
                elseif ($l -match '^sprt:\s*(.*)$') { $sprt = $Matches[1].Trim() }
            }
        }
        if (-not $tc -and $title -match ' at (\S+)\s*$') { $tc = $Matches[1] }
        $ageMin = ((Get-Date) - $m.Last).TotalMinutes
        $state = if ($finished) { "finished" } elseif ($m.Log -and ((Get-Date) - $m.Log.LastWriteTime).TotalMinutes -le 5) { "running" } else { "stopped" }
        $live = $null
        # Live score: only the end of match.log, and only for running or recent matches.
        if ($m.Log -and ($state -eq "running" -or $ageMin -le 2880)) {
            $key = "tail:" + $m.Log.FullName
            $stamp = $m.Log.LastWriteTimeUtc.Ticks.ToString() + ":" + $m.Log.Length
            if ($script:cache.ContainsKey($key) -and $script:cache[$key].Stamp -eq $stamp) { $live = $script:cache[$key].Lines }
            else {
                $tail = @(Read-Tail $m.Log.FullName 80)
                $live = Read-LiveBlock $tail
                $script:cache[$key] = @{ Stamp = $stamp; Lines = $live }
            }
        }
        $games = $null
        if ($live -and $live.Contains("games")) { $games = $live.games }
        elseif ($m.Sum) { foreach ($l in @(Read-Lines $m.Sum.FullName)) { if ($l -match '^Games:\s*(\d+)') { $games = [int]$Matches[1]; break } } }
        return [pscustomobject]@{
            id = $id; root = $m.Root; kind = (Get-MatchKind $id $m.Root); state = $state
            title = $title; verdict = $verdict; problems = $problems; timeFlag = $timeFlag
            tc = $tc; totalGames = (2 * $pairs); sprt = $sprt; games = $games
            updated = (Iso $m.Last); live = $live
        }
}

# One row per gauntlet (per time control): its matches' progress while it
# runs, and the result from GAUNTLET-RESULTS-<tc>.txt once it has finished.
function Get-GauntletRows($list) {
    $dir = P $pack "matches" "gauntlet"
    $rows = @()
    if (-not (Test-Path -LiteralPath $dir)) { return $rows }
    $subs = @($list | Where-Object { $_.root -eq "gauntlet" })
    $tags = @()
    foreach ($m in $subs) { if ($m.id -match '_([0-9]+p[0-9]+)$') { $tags += $Matches[1] } }
    foreach ($f in Get-ChildItem -LiteralPath $dir -Filter "GAUNTLET-RESULTS-*.txt" -ErrorAction SilentlyContinue) {
        if ($f.Name -match '^GAUNTLET-RESULTS-(.+)\.txt$') { $tags += $Matches[1] }
    }
    foreach ($tag in @($tags | Sort-Object -Unique)) {
        $mine = @($subs | Where-Object { $_.id -like "*_$tag" })
        $resFile = P $dir "GAUNTLET-RESULTS-$tag.txt"
        $res = if (Test-Path -LiteralPath $resFile) { Get-Item -LiteralPath $resFile } else { $null }
        $last = if ($res) { $res.LastWriteTime } else { [datetime]::MinValue }
        $running = @($mine | Where-Object { $_.state -eq "running" })
        $newest = [datetime]::MinValue
        foreach ($m in $mine) { $t = [datetime]::ParseExact($m.updated, "yyyy-MM-ddTHH:mm:ss", $inv); if ($t -gt $newest) { $newest = $t } }
        # The probe games come after the matches.
        foreach ($pd in Get-ChildItem -LiteralPath $dir -Directory -Filter "probe_*_$tag" -ErrorAction SilentlyContinue) {
            $pl = P $pd.FullName "probe.log"
            if ((Test-Path -LiteralPath $pl) -and -not (Test-Path -LiteralPath (P $pd.FullName "DONE.txt"))) {
                $pt = (Get-Item -LiteralPath $pl).LastWriteTime
                if (((Get-Date) - $pt).TotalMinutes -le 5) { $running += $pd.Name }
                if ($pt -gt $newest) { $newest = $pt }
            }
        }
        if ($newest -gt $last) { $last = $newest }
        $finished = $res -and -not $running.Count -and $res.LastWriteTime -ge $newest.AddMinutes(-2)
        $state = if ($running.Count) { "running" } elseif ($finished) { "finished" } else { "stopped" }
        $played = 0; $total = 0; $opps = @()
        foreach ($m in $mine) {
            if ($m.games) { $played += $m.games }
            $total += $m.totalGames
            if ($m.id -match '^gauntlet_(?:on|off)_vs_(.+?)_[0-9a-f]{6,}_') { if ($opps -notcontains $Matches[1]) { $opps += $Matches[1] } }
        }
        $tc = ""; $verdict = ""; $perOpp = @(); $live = [ordered]@{}; $range = ""
        foreach ($m in $mine) { if ($m.tc) { $tc = $m.tc; break } }
        if ($finished) {
            $opps = @()
            foreach ($l in @(Read-Lines $res.FullName)) {
                if (-not $tc -and $l -match ' at (\S+), net ') { $tc = $Matches[1] }
                elseif ($l -match '^Each version: (\d+) games') { $total = 2 * [int]$Matches[1]; $played = $total }
                elseif ($l -match '^\s+(\S+)\s+on ([\d.]+)%.*off ([\d.]+)%.*on - off ([+-]?[\d.]+) \+/- ([\d.]+)') {
                    $perOpp += ("{0}: on {1}%, off {2}%, {3} +/- {4} Elo" -f $Matches[1], $Matches[2], $Matches[3], $Matches[4], $Matches[5])
                    if ($opps -notcontains $Matches[1]) { $opps += $Matches[1] }
                }
                elseif ($l -match '^Combined: on ([\d.]+)%, off ([\d.]+)%.*on - off ([+-]?[\d.]+) \+/- ([\d.]+) Elo') {
                    $live.score = Parse-Number $Matches[1]; $live.offScore = Parse-Number $Matches[2]
                    $live.elo = $Matches[3].TrimStart('+'); $live.eloError = $Matches[4]; $onText = $Matches[1]; $offText = $Matches[2]; $eloText = $Matches[3]
                }
                elseif ($l -match '^(ON IS BETTER|ON IS WORSE|NOT SETTLED)') {
                    $verdict = @{ "ON IS BETTER" = "PASS"; "ON IS WORSE" = "FAIL"; "NOT SETTLED" = "UNDECIDED" }[$Matches[1]]
                    $range = ($l -replace '^[A-Z ]+:\s*', '').TrimEnd('.')
                }
            }
            if ($live.Contains("elo")) {
                $verdict += (": clock-lead on minus off {0} +/- {1} Elo (on {2}%, off {3}%)" -f $eloText, $live.eloError, $onText, $offText)
            }
            if ($range) { $verdict += "; " + $range }
            $verdict += "."
        } else {
            $now = if ($running.Count) { "playing " + (($running | ForEach-Object { if ($_ -is [string]) { "the probe games" } else { $_.id -replace '^gauntlet_(on|off)_vs_(.+?)_[0-9a-f]{6,}_.*$', '$1 vs $2' } }) -join ", ") + "; " } else { "" }
            $verdict = "Not finished: " + $now + "the result comes when every match has finished."
        }
        # While it runs, count the matches still to come: each opponent plays
        # "on" and "off" (opponents from an earlier gauntlet's results file).
        if (-not $finished) {
            $nOpp = $opps.Count
            foreach ($rf in Get-ChildItem -LiteralPath $dir -Filter "GAUNTLET-RESULTS-*.txt" -ErrorAction SilentlyContinue) {
                $n = @(Read-Lines $rf.FullName | Where-Object { $_ -match '^\s+\S+\s+on [\d.]+%' }).Count
                if ($n -gt $nOpp) { $nOpp = $n }
            }
            $each = 0; foreach ($m in $mine) { if ($m.totalGames -gt $each) { $each = $m.totalGames } }
            if ($each -and $nOpp) { $total = [math]::Max($total, $each * 2 * $nOpp) }
        }
        $live.games = $played
        $live.players = "coach4 with clock-lead on and off" + $(if ($opps.Count) { " vs " + ($opps -join ", ") } else { "" })
        $rows += [pscustomobject]@{
            id = "gauntlet_$tag"; root = "gauntlet"; group = $true; kind = "option: clock-lead gauntlet"; state = $state
            title = "Clock-lead gauntlet at $tc"; verdict = $verdict; problems = ""; timeFlag = ""
            tc = $tc; totalGames = $total; sprt = ""; games = $played; perOpponent = $perOpp
            updated = (Iso $last); live = $live
        }
    }
    return $rows
}

# ---------- Calibrations ----------
function Get-Calibrations {
    $dir = P $pack "calibration"
    $out = @()
    if (-not (Test-Path -LiteralPath $dir)) { return ,$out }
    foreach ($f in Get-ChildItem -LiteralPath $dir -Filter "CALIBRATION-RESULTS-*.txt" -ErrorAction SilentlyContinue) {
        $lines = @(Read-Lines $f.FullName)
        $est = $lines | Where-Object { $_ -match '^Combined estimate: (\d+) \+/- (\d+) \(95%\), from (\d+) games' } | Select-Object -First 1
        $rating = $null; $pm = $null; $games = $null
        if ($est -and $est -match '^Combined estimate: (\d+) \+/- (\d+) \(95%\), from (\d+) games') {
            $rating = [int]$Matches[1]; $pm = [int]$Matches[2]; $games = [int]$Matches[3]
        }
        $netLine = $lines | Where-Object { $_ -match '^Net: (.+)$' } | Select-Object -First 1
        $net = if ($netLine -and $netLine -match '^Net: (.+)$') { [IO.Path]::GetFileName(($Matches[1].Trim() -replace '\\', '/')) } else { "" }
        $out += [pscustomobject]@{
            file = $f.Name; rating = $rating; error = $pm; games = $games; net = $net
            date = (Iso $f.LastWriteTime); text = (($lines | Select-Object -First 40) -join "`n")
        }
    }
    return ,$out
}

# ---------- Gauntlets used as calibration ----------
# A gauntlet (run_clocklead_gauntlet.ps1) plays Coach against engines with a
# CCRL Blitz rating, so each opponent gives a rating estimate for Coach:
# opponent rating + Elo from Coach's score. Sir chose (Dec 20) to use the
# clock-lead gauntlet as the calibration. Ratings come from engines.txt;
# opponents added by hand on Sir's PC fall back to the ratings below.
$knownRatings = @{ "Jackknife-2.0.0" = 3176; "Bit-Genie" = 3087; "Mantissa" = 3312; "byte-knight" = 2862; "Blunder-7.6.0" = 2631 }
function Get-Ratings {
    $r = @{}
    foreach ($k in $knownRatings.Keys) { $r[$k] = [double]$knownRatings[$k] }
    foreach ($f in @((P $selfRepo "coach4" "pack" "engines.txt"), (P $pack "engines.txt"))) {
        if (-not (Test-Path -LiteralPath $f)) { continue }
        foreach ($raw in @(Read-Lines $f)) {
            $line = ($raw -replace '#.*$', '').Trim()
            $x = $line -split '\s+'
            if ($x.Count -ge 2) { $v = 0.0; if ([double]::TryParse($x[1], [Globalization.NumberStyles]::Float, $inv, [ref]$v)) { $r[$x[0]] = $v } }
        }
    }
    return $r
}
function Get-Gauntlets {
    $dir = P $pack "matches" "gauntlet"
    $out = @()
    if (-not (Test-Path -LiteralPath $dir)) { return ,$out }
    $ratings = Get-Ratings
    foreach ($f in Get-ChildItem -LiteralPath $dir -Filter "GAUNTLET-RESULTS-*.txt" -ErrorAction SilentlyContinue) {
        $lines = @(Read-Lines $f.FullName)
        $tc = ""; $net = ""; $perOpp = 0
        if ($lines.Count -and $lines[0] -match ' at (\S+), net (\S+)') { $tc = $Matches[1]; $net = $Matches[2] }
        foreach ($l in $lines) { if ($l -match '(\d+) per opponent') { $perOpp = [int]$Matches[1]; break } }
        $anchors = @()
        foreach ($l in $lines) {
            if ($l -match '^\s+(\S+)\s+on ([\d.]+)% \(([+-]?\d+) Elo\)\s+off ([\d.]+)%') {
                $name = $Matches[1]; $on = (Parse-Number $Matches[2]) / 100.0; $off = (Parse-Number $Matches[4]) / 100.0
                $rating = if ($ratings.ContainsKey($name)) { $ratings[$name] } else { $null }
                $sc = [math]::Min(0.99, [math]::Max(0.01, $on))
                $elo = -400.0 * [math]::Log10(1.0 / $sc - 1.0)
                # 95% error from the score alone (draws make it smaller; this errs wide).
                $err = if ($perOpp -gt 0) { 1.96 * 400.0 / [math]::Log(10) * [math]::Sqrt($sc * (1 - $sc) / $perOpp) / ($sc * (1 - $sc)) } else { $null }
                $anchors += [pscustomobject]@{
                    name = $name; rating = $rating; score = [math]::Round(100 * $on, 1); offScore = [math]::Round(100 * $off, 1)
                    elo = [math]::Round($elo, 1); err = $(if ($err) { [math]::Round($err, 1) } else { $null })
                    estimate = $(if ($rating -ne $null) { [math]::Round($rating + $elo) } else { $null })
                }
            }
        }
        $used = @($anchors | Where-Object { $_.estimate -ne $null })
        $avg = $null; $spread = $null; $stat = $null
        if ($used.Count) {
            $avg = [math]::Round(($used | Measure-Object -Property estimate -Average).Average)
            $spread = [math]::Round(($used | Measure-Object -Property estimate -Maximum).Maximum - ($used | Measure-Object -Property estimate -Minimum).Minimum)
            $sq = 0.0; foreach ($u in $used) { if ($u.err) { $sq += $u.err * $u.err } }
            $stat = [math]::Round([math]::Sqrt($sq) / $used.Count, 1)
        }
        $out += [pscustomobject]@{
            file = $f.Name; date = (Iso $f.LastWriteTime); tc = $tc; net = $net; gamesPerOpponent = $perOpp
            anchors = $anchors; rating = $avg; spread = $spread; statErr = $stat
            missing = @($anchors | Where-Object { $_.estimate -eq $null } | ForEach-Object { $_.name })
        }
    }
    return ,$out
}

# ---------- Search tunes ----------
function Get-Tunes {
    $dir = P $pack "search-tune"
    $out = @()
    if (-not (Test-Path -LiteralPath $dir)) { return ,$out }
    foreach ($d in Get-ChildItem -LiteralPath $dir -Directory -Filter "run-*" -ErrorAction SilentlyContinue) {
        $res = P $d.FullName "TUNE-RESULTS.txt"
        $hist = P $d.FullName "history.csv"
        $cfg = P $d.FullName "config.txt"
        $round = 0; $rounds = 0; $games = 0; $tc = ""; $faults = ""; $settings = @(); $last = [datetime]::MinValue
        if (Test-Path -LiteralPath $res) {
            $lines = @(Read-Lines $res)
            $item = Get-Item -LiteralPath $res
            if ($item.LastWriteTime -gt $last) { $last = $item.LastWriteTime }
            if ($lines[0] -match 'round (\d+) of (\d+), (\d+) games at (\S+?)\.?$') {
                $round = [int]$Matches[1]; $rounds = [int]$Matches[2]; $games = [int]$Matches[3]; $tc = $Matches[4]
            }
            # The settings table: every "NAME start now" line after the "Setting" header,
            # up to the first blank line (older tuners wrote no "Games lost" line).
            $inTable = $false
            foreach ($l in $lines | Select-Object -Skip 1) {
                if ($l -match '^Games lost on time') { $faults = $l; continue }
                if ($l -match '^Setting\s+start\s+now') { $inTable = $true; continue }
                if (-not $inTable) { continue }
                if (-not $l.Trim()) { break }
                if ($l -match '^\s*([A-Za-z0-9_]+)\s+(-?[\d.]+)\s+(-?[\d.]+)\s*$') {
                    $settings += [pscustomobject]@{ name = $Matches[1]; start = (Parse-Number $Matches[2]); now = (Parse-Number $Matches[3]) }
                }
            }
        }
        $net = ""; $totalGames = 0; $pairs = 0
        if (Test-Path -LiteralPath $cfg) {
            foreach ($l in @(Read-Lines $cfg)) {
                if ($l -match '^net (.+)$') { $net = [IO.Path]::GetFileName(($Matches[1].Trim() -replace '\\', '/')) }
                elseif ($l -match '^games (\d+)') { $totalGames = [int]$Matches[1] }
                elseif ($l -match '^pairs (\d+)') { $pairs = [int]$Matches[1] }
                elseif (-not $tc -and $l -match '^tc (\S+)') { $tc = $Matches[1] }
            }
        }
        if (-not $rounds -and $totalGames -and $pairs) { $rounds = [math]::Max(1, [int][math]::Floor($totalGames / (2 * $pairs))) }
        # Score of the "plus" side over the whole run, from history.csv.
        $w = 0; $lo = 0; $dr = 0
        if (Test-Path -LiteralPath $hist) {
            $hItem = Get-Item -LiteralPath $hist
            if ($hItem.LastWriteTime -gt $last) { $last = $hItem.LastWriteTime }
            foreach ($l in @(Read-Lines $hist | Select-Object -Skip 1)) {
                $c = $l -split ','
                if ($c.Count -ge 4) { $w += [int]$c[1]; $lo += [int]$c[2]; $dr += [int]$c[3] }
            }
        }
        $roundPgn = P $d.FullName "round" "round.pgn"
        if (Test-Path -LiteralPath $roundPgn) {
            $rp = Get-Item -LiteralPath $roundPgn
            if ($rp.LastWriteTime -gt $last) { $last = $rp.LastWriteTime }
        }
        # The tuner's own transcript (tune-*.log) grows while it plays.
        $transcript = Get-ChildItem -LiteralPath $d.FullName -Filter "tune-*.log" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($transcript -and $transcript.LastWriteTime -gt $last) { $last = $transcript.LastWriteTime }
        if ($last -eq [datetime]::MinValue) { $last = $d.LastWriteTime }
        $done = ($rounds -gt 0 -and $round -ge $rounds)
        $state = if ($done) { "finished" } elseif (((Get-Date) - $last).TotalMinutes -le 10) { "running" } else { "stopped" }
        $out += [pscustomobject]@{
            run = $d.Name; net = $net; round = $round; rounds = $rounds; gamesPlayed = $games; totalGames = $totalGames
            tc = $tc; faults = $faults; state = $state; updated = (Iso $last)
            plusWins = $w; plusLosses = $lo; draws = $dr; settings = $settings
        }
    }
    return ,@($out | Sort-Object updated -Descending)
}

# ---------- Training (overnight queue) ----------
# ---------- Training runs started by hand (Sir, Dec 20) ----------
# A coach4-trainer "train" run started outside the overnight queue writes its
# checkpoints to its own --out folder (<out>\<id>-<N> every 10 superbatches),
# so find running trainers and read their command lines.
function Get-TrainerProcesses {
    $list = @()
    if ($env:OS -eq "Windows_NT") {
        try {
            foreach ($p in @(Get-CimInstance Win32_Process -Filter "Name='coach4-trainer.exe'" -ErrorAction Stop)) {
                $list += [pscustomobject]@{ pid = [int]$p.ProcessId; started = $p.CreationDate; commandLine = "" + $p.CommandLine; exe = "" + $p.ExecutablePath }
            }
        } catch { }
    } else {
        foreach ($p in @(Get-Process -Name "coach4-trainer" -ErrorAction SilentlyContinue)) {
            $list += [pscustomobject]@{ pid = $p.Id; started = $p.StartTime; commandLine = "" + $p.CommandLine; exe = "" + $p.Path }
        }
    }
    return $list
}
function Split-CommandLine([string]$line) {
    $tokens = @()
    foreach ($m in [regex]::Matches($line, '"((?:[^"\\]|\\.)*)"|(\S+)')) {
        if ($m.Groups[1].Success) { $tokens += $m.Groups[1].Value } else { $tokens += $m.Groups[2].Value }
    }
    return ,$tokens
}
function Get-TrainerRuns($procs) {
    $runs = @()
    foreach ($p in @($procs)) {
        $t = Split-CommandLine $p.commandLine
        $i = [array]::IndexOf($t, "train")
        if ($i -lt 0) { continue }
        $opts = @{}; $rest = @()
        for ($j = $i + 1; $j -lt $t.Count; $j++) {
            if ($t[$j] -like "--*") { if ($j + 1 -lt $t.Count) { $opts[$t[$j]] = $t[$j + 1]; $j++ } }
            else { $rest += $t[$j] }
        }
        $id = $(if ($opts.ContainsKey("--id")) { $opts["--id"] } else { "coach4-768x256" })
        $total = 40; if ($opts.ContainsKey("--superbatches")) { [void][int]::TryParse($opts["--superbatches"], [ref]$total) }
        $first = 1; if ($opts.ContainsKey("--start")) { [void][int]::TryParse($opts["--start"], [ref]$first) }
        $out = $(if ($opts.ContainsKey("--out")) { $opts["--out"] } else { "checkpoints" })
        if (-not [IO.Path]::IsPathRooted($out)) {
            # A relative --out is under the folder it was started from; the trainer folder is the usual one.
            $exeDir = $(if ($p.exe) { Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $p.exe)) } else { "" })
            $cands = @((P $Repo "coach4" "trainer" $out))
            if ($exeDir) { $cands = @((P $exeDir $out)) + $cands }
            $found = $cands | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
            $out = $(if ($found) { $found } else { $cands[-1] })
        }
        $cps = @()
        if (Test-Path -LiteralPath $out) {
            foreach ($c in Get-ChildItem -LiteralPath $out -Directory -ErrorAction SilentlyContinue) {
                if ($c.Name -match ('^' + [regex]::Escape($id) + '-(\d+)$')) { $cps += [pscustomobject]@{ n = [int]$Matches[1]; time = $c.LastWriteTime } }
            }
        }
        $cps = @($cps | Sort-Object n)
        $started = $p.started
        # Exact: bullet prints each superbatch only to the console, so a log
        # exists only when the output was sent to a file, as the overnight
        # queue does (<id>-train.log) or a run started with "> file.log".
        $exact = $null; $logFile = $null; $progress = $null
        # Exact, first choice: <out>\<id>.progress.json, which the trainer
        # rewrites after each superbatch (Sir, Dec 20: "Add it for next time").
        $pf = P $out "$id.progress.json"
        if (Test-Path -LiteralPath $pf) {
            try {
                $pj = (Read-Text $pf) | ConvertFrom-Json
                $pItem = Get-Item -LiteralPath $pf
                $upd = $pItem.LastWriteTime
                $u = $pj.updated_utc
                # PowerShell 7 turns an ISO date in JSON into a DateTime; 5.1 keeps the text.
                if ($u -is [datetime]) { $upd = $(if ($u.Kind -eq [DateTimeKind]::Local) { $u } else { [datetime]::SpecifyKind($u, [DateTimeKind]::Utc).ToLocalTime() }) }
                elseif ($u) { try { $upd = ([datetime]::Parse("" + $u, [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::AdjustToUniversal -bor [Globalization.DateTimeStyles]::AssumeUniversal)).ToLocalTime() } catch { } }
                if (-not $started -or $pItem.LastWriteTime -ge $started.AddMinutes(-1)) {
                    $last = 0.0; if ($pj.seconds_last_superbatch -ne $null) { $last = [double]$pj.seconds_last_superbatch }
                    $ageS = ((Get-Date) - $upd).TotalSeconds
                    $progress = [pscustomobject]@{
                        superbatch = [int]$pj.superbatch; superbatches = $(if ($pj.superbatches) { [int]$pj.superbatches } else { $null })
                        updated = (Iso $upd); secondsLast = $(if ($last -gt 0) { [math]::Round($last) } else { $null })
                        loss = $pj.loss; stalled = ($last -gt 0 -and $ageS -gt 3 * $last)
                    }
                    $exact = $progress.superbatch; $logFile = $pf
                    if ($progress.superbatches) { $total = $progress.superbatches }
                }
            } catch { }
        }
        $logDirs = @($out, (P $overnight "logs"))
        if ($exact -ne $null) { $logDirs = @() }
        foreach ($ld in $logDirs) {
            if (-not (Test-Path -LiteralPath $ld)) { continue }
            foreach ($lf in @(Get-ChildItem -LiteralPath $ld -File -Filter "*.log" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending)) {
                if ($started -and $lf.LastWriteTime -lt $started) { continue }
                if ($ld -ne $out -and $lf.Name -ne "$id-train.log") { continue }
                foreach ($raw in @(Read-Tail $lf.FullName 40)) {
                    $l = $raw -replace "\x1b\[[0-9;]*m", ""
                    if ($l -match '(?i)superbatch\s*[:#]?\s*(\d+)') { $exact = [int]$Matches[1]; $logFile = $lf.FullName }
                }
                if ($exact -ne $null) { break }
            }
            if ($exact -ne $null) { break }
        }
        $last = $(if ($cps.Count) { $cps[-1] } else { $null })
        $per = $null
        if ($cps.Count -ge 2) { $per = ($cps[-1].time - $cps[0].time).TotalSeconds / ($cps[-1].n - $cps[0].n) }
        elseif ($last -and $started -and $last.n -ge $first) { $per = ($last.time - $started).TotalSeconds / ($last.n - $first + 1) }
        # Before this run's second checkpoint, the speed of an earlier run of
        # the same width (from its checkpoint times) stands in.
        if ($progress -and $progress.secondsLast) { $per = $progress.secondsLast }
        $perFrom = $(if ($per) { "this run" } else { $null })
        if (-not $per) {
            $hid = 0; [void][int]::TryParse($(if ($opts.ContainsKey("--hidden")) { $opts["--hidden"] } else { "256" }), [ref]$hid)
            $seen = @()
            foreach ($dir in @($out, (P $Repo "coach4" "trainer" "checkpoints"))) {
                if (-not (Test-Path -LiteralPath $dir) -or $seen -contains $dir) { continue }
                $seen += $dir
                $groups = @{}
                foreach ($c in Get-ChildItem -LiteralPath $dir -Directory -ErrorAction SilentlyContinue) {
                    if ($c.Name -notmatch '^(.+)-(\d+)$' -or $Matches[1] -eq $id) { continue }
                    $q = P $c.FullName "quantised.bin"
                    if (-not (Test-Path -LiteralPath $q)) { continue }
                    if ([math]::Round((Get-Item -LiteralPath $q).Length / (2 * (768 + 1 + 2))) -ne $hid) { continue }
                    $k = $Matches[1]
                    if (-not $groups.ContainsKey($k)) { $groups[$k] = @() }
                    $groups[$k] += [pscustomobject]@{ n = [int]$Matches[2]; time = $c.LastWriteTime }
                }
                foreach ($k in $groups.Keys) {
                    $g = @($groups[$k] | Sort-Object n)
                    if ($g.Count -ge 2 -and $g[-1].n -gt $g[0].n) {
                        $v = ($g[-1].time - $g[0].time).TotalSeconds / ($g[-1].n - $g[0].n)
                        if ($v -gt 0) { $per = $v; $perFrom = "earlier run $k"; break }
                    }
                }
                if ($per) { break }
            }
        }
        $estimate = $null
        if ($per -and $per -gt 0 -and $started) {
            $estimate = [math]::Min($total, $first - 1 + [math]::Floor(((Get-Date) - $started).TotalSeconds / $per))
            if ($last -and $estimate -lt $last.n) { $estimate = $last.n }
        }
        $data = @()
        if ($rest.Count) { foreach ($f in ($rest[0] -split '\+')) { if ($f.Trim()) { $data += (Split-Path -Leaf $f.Trim()) } } }
        $runs += [pscustomobject]@{
            pid = $p.pid; id = $id; superbatches = $total; start = $first; out = $out
            hidden = $(if ($opts.ContainsKey("--hidden")) { $opts["--hidden"] } else { "256" })
            data = $data; started = $(if ($started) { Iso $started } else { $null })
            checkpoint = $(if ($last) { $last.n } else { 0 }); checkpointTime = $(if ($last) { Iso $last.time } else { $null })
            secondsPerSuperbatch = $(if ($per) { [math]::Round($per) } else { $null })
            superbatchEstimate = $estimate; speedFrom = $perFrom
            superbatchExact = $exact; logFile = $logFile; progress = $progress
            eta = $(if ($per -and ($exact -ne $null -or $estimate -ne $null)) { Iso ((Get-Date).AddSeconds(($total - $(if ($exact -ne $null) { $exact } else { $estimate })) * $per)) } else { $null })
        }
    }
    return ,$runs
}

function Get-Training {
    $result = [ordered]@{ queue = @(); current = $null; results = @(); running = (Get-TrainerRuns (Get-TrainerProcesses)) }
    $queueFile = P $trainerWin "queue.txt"
    if (Test-Path -LiteralPath $queueFile) {
        $q = @()
        foreach ($l in @(Read-Lines $queueFile)) {
            if ($l -match '^\s*net\s+(\S+)\s+(\d+)\s+(\d+)\s+(\d+)\s+([\d.]+)') {
                $q += [pscustomobject]@{ id = $Matches[1]; width = [int]$Matches[2]; qb = [int]$Matches[3]; superbatches = [int]$Matches[4]; wdl = $Matches[5] }
            }
        }
        $result.queue = $q
    }
    $logs = P $overnight "logs"
    if (Test-Path -LiteralPath $logs) {
        $newest = Get-ChildItem -LiteralPath $logs -Filter "*-train.log" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($newest) {
            $id = $newest.Name -replace '-train\.log$', ''
            $tail = @(Read-Tail $newest.FullName 60)
            $sb = 0; $total = 0
            foreach ($raw in $tail) {
                $l = $raw -replace "\x1b\[[0-9;]*m", ""
                if ($l -match '(?i)superbatch\s*[:#]?\s*(\d+)\s*(?:/|of)\s*(\d+)') { $sb = [int]$Matches[1]; $total = [int]$Matches[2] }
                elseif ($l -match '(?i)superbatch\s*[:#]?\s*(\d+)') { $sb = [int]$Matches[1] }
            }
            if (-not $total) { foreach ($q in $result.queue) { if ($q.id -eq $id) { $total = $q.superbatches } } }
            # Checkpoints are saved every 10 superbatches: a floor when the log shows none.
            $cpDir = P $Repo "coach4" "trainer" "checkpoints"
            if (Test-Path -LiteralPath $cpDir) {
                foreach ($c in Get-ChildItem -LiteralPath $cpDir -Directory -Filter "$id-*" -ErrorAction SilentlyContinue) {
                    if ($c.Name -match ('^' + [regex]::Escape($id) + '-(\d+)$') -and [int]$Matches[1] -gt $sb) { $sb = [int]$Matches[1] }
                }
            }
            $age = ((Get-Date) - $newest.LastWriteTime).TotalMinutes
            $result.current = [pscustomobject]@{
                id = $id; superbatch = $sb; superbatches = $total
                state = $(if ($age -le 5) { "running" } else { "idle" }); updated = (Iso $newest.LastWriteTime)
                lastLine = $(if ($tail.Count) { $tail[$tail.Count - 1] -replace "\x1b\[[0-9;]*m", "" } else { "" })
            }
        }
    }
    $resFile = P $trainerWin "OVERNIGHT-RESULTS.txt"
    if (Test-Path -LiteralPath $resFile) { $result.results = @(Read-Lines $resFile | Select-Object -Last 15) }
    return $result
}

# ---------- Training totals ----------
# coach4\pack\history\TRAINING-TOTALS.csv from training_totals.py (coach4/nnue):
# positions processed per net (superbatches x 100,007,936), which net is
# best, and the data files' own position counts from data-counts.json.
function Get-TrainingTotals {
    $hist = P $pack "history"
    $csv = P $hist "TRAINING-TOTALS.csv"
    if (-not (Test-Path -LiteralPath $csv)) { return $null }
    # Trim each line: the CSV ends lines with CRLF, and a stray CR would stay
    # on the last field (Best) in Windows PowerShell 5.1.
    $rows = @(Read-Lines $csv | ForEach-Object { $_.TrimEnd("`r") } | Where-Object { $_.Trim() } | ConvertFrom-Csv)
    $nets = @()
    $total = [long]0
    foreach ($r in $rows) {
        $pos = [long]0; [void][long]::TryParse(("" + $r.PositionsProcessed).Trim(), [ref]$pos)
        $sb = 0; [void][int]::TryParse(("" + $r.Superbatches).Trim(), [ref]$sb)
        $width = 0; [void][int]::TryParse(("" + $r.HiddenFromFileSize).Trim(), [ref]$width)
        # Filled in by --count-data (since 11966c2); empty until then.
        $kept = $null; $k = [long]0; if ([long]::TryParse(("" + $r.SourcePositionsKept).Trim(), [ref]$k)) { $kept = $k }
        $uniq = $null; $u = [long]0; if ([long]::TryParse(("" + $r.UniquePositionsEstimate).Trim(), [ref]$u)) { $uniq = $u }
        $total += $pos
        $nets += [pscustomobject]@{
            net = $r.Net; checkpoint = $r.Checkpoint; superbatches = $sb; positions = $pos; width = $width
            sourceKept = $kept; unique = $uniq
            data = $r.DataFiles; dataSource = $r.DataSource; sha12 = $r.NetSha12; trainedOn = $r.TrainedOn
            best = (("" + $r.Best).Trim() -eq "yes")
        }
    }
    $cache = $null
    $countsFile = P $hist "data-counts.json"
    if (Test-Path -LiteralPath $countsFile) { try { $cache = (Read-Text $countsFile) | ConvertFrom-Json } catch { $cache = $null } }
    $files = @()
    foreach ($n in $nets) {
        foreach ($f in ("" + $n.data) -split '\s*\+\s*') { $f = $f.Trim(); if ($f -and $f -ne "unknown" -and $files -notcontains $f) { $files += $f } }
    }
    $data = @()
    foreach ($f in $files) {
        $hit = $null
        if ($cache) {
            foreach ($prop in $cache.PSObject.Properties) {
                if ($prop.Name.StartsWith($f + "|")) {
                    if (-not $hit -or ("" + $prop.Value.counted) -gt ("" + $hit.counted)) { $hit = $prop.Value }
                }
            }
        }
        $data += [pscustomobject]@{
            file = $f
            positions = $(if ($hit) { [long]$hit.positions } else { $null })
            kept = $(if ($hit) { [long]$hit.kept_by_filter } else { $null })
            counted = $(if ($hit) { "" + $hit.counted } else { $null })
            unique = $(if ($hit -and $hit.unique_estimate -ne $null) { [long]$hit.unique_estimate } else { $null })
        }
    }
    # TRAINING-TOTALS.json: the totals over all data files (since 11966c2).
    $summary = $null
    $sumFile = P $hist "TRAINING-TOTALS.json"
    if (Test-Path -LiteralPath $sumFile) { try { $summary = (Read-Text $sumFile) | ConvertFrom-Json } catch { $summary = $null } }
    return [pscustomobject]@{
        summary = $summary
        file = $csv; updated = (Iso (Get-Item -LiteralPath $csv).LastWriteTime)
        best = @($nets | Where-Object { $_.best } | Select-Object -First 1)[0]
        nets = $nets; netCount = $nets.Count; allPositions = $total; data = $data
    }
}

# ---------- Engine version ----------
# The engine's version from its Cargo.toml in this checkout (coach3\Cargo.toml,
# [package] version), so the page names the engine as the branch does.
function Get-EngineInfo {
    $toml = P $Repo "coach3" "Cargo.toml"
    if (-not (Test-Path -LiteralPath $toml)) { return $null }
    $inPackage = $false
    foreach ($l in @(Read-Lines $toml)) {
        if ($l -match '^\s*\[(.+)\]\s*$') { $inPackage = ($Matches[1].Trim() -eq "package"); continue }
        if ($inPackage -and $l -match '^\s*version\s*=\s*"([^"]+)"') { return [pscustomobject]@{ version = $Matches[1]; file = $toml } }
    }
    return $null
}

# ---------- Processes ----------
function Get-Work {
    $names = @{}
    foreach ($p in Get-Process -ErrorAction SilentlyContinue) {
        $n = $p.ProcessName.ToLower()
        if ($n -eq "fastchess" -or $n -like "coach*" -or $n -eq "cargo" -or $n -eq "rustc" -or $n -like "bullet*") {
            if (-not $names.ContainsKey($n)) { $names[$n] = 0 }
            $names[$n]++
        }
    }
    $list = @()
    foreach ($k in ($names.Keys | Sort-Object)) { $list += [pscustomobject]@{ name = $k; count = $names[$k] } }
    return ,$list
}

# ---------- Git (every 5 minutes) ----------
function Invoke-Git([string]$dir, [string[]]$gitArgs, [int]$timeoutMs = 20000) {
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = "git"
    $quoted = @()
    foreach ($a in (@("-C", $dir) + $gitArgs)) { if ($a -match '[\s"]') { $quoted += '"' + ($a -replace '"', '\"') + '"' } else { $quoted += $a } }
    $psi.Arguments = $quoted -join " "
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.CreateNoWindow = $true
    $psi.EnvironmentVariables["GIT_TERMINAL_PROMPT"] = "0"
    $proc = [Diagnostics.Process]::Start($psi)
    $stdout = $proc.StandardOutput.ReadToEndAsync()
    $stderr = $proc.StandardError.ReadToEndAsync()
    if (-not $proc.WaitForExit($timeoutMs)) { try { $proc.Kill() } catch { }; throw "git $($gitArgs[0]) took over $([int]($timeoutMs / 1000)) s" }
    $proc.WaitForExit()
    if ($proc.ExitCode -ne 0) { throw ("git " + ($gitArgs -join " ") + ": " + $stderr.Result.Trim()) }
    return $stdout.Result
}

function Get-GitInfo {
    # Local git is quick, so it is read every cycle (Sir, Dec 20: everything
    # refreshes on its own every 30 seconds).
    $info = [ordered]@{ repo = $Repo; branch = ""; commit = ""; date = ""; subject = "" }
    try {
        $info.branch = (Invoke-Git $Repo @("rev-parse", "--abbrev-ref", "HEAD")).Trim()
        $line = (Invoke-Git $Repo @("log", "-1", "--format=%h%x09%cI%x09%s")).Trim()
        $parts = $line -split "`t", 3
        if ($parts.Count -eq 3) { $info.commit = $parts[0]; $info.date = $parts[1]; $info.subject = $parts[2] }
    } catch { Note-Error "git" $_ }
    $script:gitCache = $info
    $script:gitTime = Get-Date
    return $info
}

# ---------- AI status ----------
function Get-AiStatus {
    if ($script:aiCache -and $FetchMinutes -gt 0.25 -and ((Get-Date) - $script:aiTime).TotalMinutes -lt $FetchMinutes) { return $script:aiCache }
    $text = $null; $from = ""
    if ($FetchMinutes -gt 0) {
        try {
            $refs = @($StatusBranch)
            $feed = $StatusBranch
            if ($StatusBranch -eq 'codex/coach4-dashboard-lc0') {
                $feed = 'coach4/dashboard'
                $refs += $feed
            }
            Invoke-Git $selfRepo (@("fetch", "--quiet", "origin") + $refs) 6000 | Out-Null
            $text = Invoke-Git $selfRepo @("show", "origin/$($feed):coach4/dashboard/ai-status.json")
            $from = "GitHub, branch $feed"
        } catch { Note-Error "AI status fetch" $_ }
    }
    if (-not $text) {
        $local = P $here "ai-status.json"
        if (Test-Path -LiteralPath $local) { $text = [IO.File]::ReadAllText($local); $from = "local file (not fetched)" }
    }
    $status = $null
    if ($text) {
        try { $status = $text | ConvertFrom-Json } catch { Note-Error "ai-status.json" $_ }
    }
    # Is a newer dashboard on GitHub? (Only after a fetch; the page offers an Update button.)
    $version = $null
    if ($FetchMinutes -gt 0) { $version = Get-DashboardVersion $selfRepo $StatusBranch }
    $script:aiCache = [ordered]@{ from = $from; fetched = (Iso (Get-Date)); status = $status; version = $version }
    $script:aiTime = Get-Date
    return $script:aiCache
}

# ---------- Only one updater ----------
function Stop-OtherUpdaters {
    # Stops other PowerShell processes running this script (an old updater
    # left open). Nothing else is touched.
    $stopped = 0
    try {
        foreach ($id in (Get-ScriptProcessIds "update_dashboard.ps1")) {
            try { Stop-Process -Id $id -Force -ErrorAction Stop; $stopped++ } catch { }
        }
    } catch { }
    if ($stopped) { Write-Host "Stopped $stopped other dashboard updater(s)." -ForegroundColor Yellow; Start-Sleep -Seconds 1 }
}

$startedAt = Iso (Get-Date)

# ---------- One update ----------
function Update-Once {
    $script:errors = @()
    $start = Get-Date
    $data = [ordered]@{ generated = (Iso (Get-Date)); interval = $Interval; repo = $Repo; host = [Environment]::MachineName; updaterPid = $PID; updaterStarted = $startedAt }
    # The page reloads itself when dashboard.html changes (after a pull).
    $page = P $here "dashboard.html"
    if (Test-Path -LiteralPath $page) { $data.pageStamp = (Get-Item -LiteralPath $page).LastWriteTimeUtc.Ticks.ToString() }
    $parts = @(
        @("leela", "Leela labels and trial", { Get-LcPanels $script:Data }),
        @("cycleLoop", "loop status", { Read-LoopStatus $LoopStatus }),
        @("bestNet", "best net", { Get-BestNet }), @("history", "Elo history", { Get-History }),
        @("matches", "matches", { Get-Matches }), @("calibrations", "calibrations", { Get-Calibrations }),
        @("tunes", "search tunes", { Get-Tunes }), @("gauntlets", "gauntlets", { Get-Gauntlets }), @("training", "training", { Get-Training }), @("engine", "engine version", { Get-EngineInfo }), @("trainingTotals", "training totals", { Get-TrainingTotals }), @("pc", "PC health", { Get-PcHealth }),
        @("processes", "processes", { Get-Work }), @("git", "git", { Get-GitInfo }), @("ai", "AI status", { Get-AiStatus }),
        @("selfplay", "self-play", { Get-SelfPlay $script:Data (P $Out "selfplay-state.json") (P $Out "selfplay-logs") })
    )
    $times = @()
    foreach ($part in $parts) {
        $sw = [Diagnostics.Stopwatch]::StartNew()
        try { $data[$part[0]] = & $part[2] } catch { Note-Error $part[1] $_ }
        $times += ("{0} {1} ms" -f $part[1], $sw.ElapsedMilliseconds)
    }
    $data.errors = $script:errors
    $json = ConvertTo-Json -InputObject $data -Depth 8 -Compress
    $js = "window.COACH_DASH = " + $json + ";`n"
    $target = P $Out "data.js"
    $tmp = $target + ".tmp"
    [IO.File]::WriteAllText($tmp, $js, (New-Object Text.UTF8Encoding $false))
    Move-Item -LiteralPath $tmp -Destination $target -Force
    if ($Timing) { Write-Host ("Timing: " + ($times -join ", ") + "; writing data.js " + [int]((Get-Date) - $start).TotalMilliseconds + " ms in all, " + $js.Length + " characters") }
    return $data
}

if ($StopOthers) { Stop-OtherUpdaters }

if ($Once) {
    $d = Update-Once
    Write-Host "Wrote $(P $Out 'data.js')"
    if ($d.errors.Count) { $d.errors | ForEach-Object { Write-Host "  note: $_" -ForegroundColor Yellow } }
    return
}

# One updater at a time (a second START_DASHBOARD.cmd only opens the page).
$mutex = New-Object Threading.Mutex($false, "CoachDashboardUpdater")
$haveLock = $false
# A stopped updater leaves the lock "abandoned": that still means it is ours now.
try { $haveLock = $mutex.WaitOne(0) } catch [Threading.AbandonedMutexException] { $haveLock = $true }
if (-not $haveLock) {
    Write-Host "A Coach dashboard updater is already running; this one stops." -ForegroundColor Yellow
    return
}
Write-Host "Coach dashboard updater: reading $Repo every $Interval s (read only, Idle priority). Close this window to stop it." -ForegroundColor Cyan
$selfStamp = (Get-Item -LiteralPath $PSCommandPath).LastWriteTimeUtc
while ($true) {
    # After a pull changes this script, start the new one and stop this one.
    if ((Get-Item -LiteralPath $PSCommandPath).LastWriteTimeUtc -ne $selfStamp) {
        Write-Host "The updater script changed; restarting it." -ForegroundColor Cyan
        $exe = (Get-Process -Id $PID).Path
        $argList = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ('"' + $PSCommandPath + '"'), "-Repo", ('"' + $Repo + '"'),
            "-LoopStatus", ('"' + $LoopStatus + '"'), "-Interval", "$Interval", "-FetchMinutes", "$FetchMinutes", "-StatusBranch", $StatusBranch, "-Out", ('"' + $Out + '"'), "-Data", ('"' + $script:Data + '"'))
        $mutex.ReleaseMutex()
        Start-Process -FilePath $exe -ArgumentList $argList -WindowStyle Minimized
        return
    }
    $timer = [Diagnostics.Stopwatch]::StartNew()
    try {
        $d = Update-Once
        $msg = "{0}  updated" -f (Get-Date -Format "HH:mm:ss")
        if ($d.errors.Count) { $msg += " (" + ($d.errors -join "; ") + ")" }
        Write-Host $msg
    } catch { Write-Host ("{0}  update failed: {1}" -f (Get-Date -Format "HH:mm:ss"), $_.Exception.Message) -ForegroundColor Yellow }
    Start-Sleep -Milliseconds ([math]::Max(1000, [int]($Interval * 1000 - $timer.ElapsedMilliseconds)))
}
