<#
Coach Elo history: one log of everything that was tested for Elo (nets,
options, search tunes, evaluation changes, calibrations), kept or dropped,
and a short readable summary.

Files (in coach4\pack\history\, not in git, so branch switches keep them):
  ELO-HISTORY.csv   every entry, one row each
  ELO-HISTORY.txt   the summary: best net now, latest calibration, the gains
                    that were kept, then every test, newest first

Every pack logs itself: run_pack.ps1 adds its match when it finishes, the
overnight queue and run_net_vs_net.ps1 mark a promoted net as kept, and
run_calibration.ps1 adds its rating estimate. Entries known from before
this log (Coach 3.1 king safety, dropped options, the first nets) come from
elo-history-seed.csv next to this script.

Run by hand:
  -Show                     print the summary
  -Scan                     add every finished match and calibration already
                            on this PC (pack\matches, pack\calibration,
                            trainer\overnight\matches) that the log lacks
  -Promote -Net <file>      make a net the best by hand: writes
                            pack\BEST_NET.txt and logs it as kept by hand;
                            add -TC -Games -EloText -Score -Verdict to record the
                            match that justified it (else the newest logged test)
  -Amend -Net <file>        correct the newest hand promotion of that net with
                            -TC -Games -EloText -Score -Verdict -Note
  -Kept -Id <id> [-Note x]  mark a logged test as kept (merged, promoted)
  -Kept -SoftPass -Id <id>  kept as a soft pass: undecided at the game cap
                            with LLR 1 or more (Sir's rule, Dec 21)
  -Dropped -Id <id> [-Note x]  mark a logged test as dropped

A decision (kept, kept by hand, dropped, parked, merged) always beats a
re-read verdict such as "undecided". A net named in pack\BEST_NET.txt by
hand counts as kept by hand. A calibration found more than once (seed,
-Scan, the calibration script) is one row, at the results file's real time.
#>
param(
    [string]$FromMatch = "",
    [switch]$Scan,
    [switch]$Show,
    [switch]$Promote,
    [switch]$Amend,
    [string]$Net = "",
    [switch]$Kept,
    [switch]$Dropped,
    [switch]$SoftPass,
    [string]$Id = "",
    [string]$Note = "",
    [switch]$Calibration,
    [string]$Rating = "",
    [string]$ErrorMargin = "",
    [string]$Games = "",
    [string]$TC = "",
    [switch]$AddRow,
    [string]$HistoryDir = "",
    [string]$Kind = "",
    [string]$What = "",
    [string]$Baseline = "",
    [string]$Score = "",
    [string]$EloText = "",
    [string]$Verdict = "",
    [string]$Status = "",
    [switch]$Quiet
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
# The seed that ships with this script, even when the log is another checkout's.
$seed = Join-Path $here "elo-history-seed.csv"
# -HistoryDir <pack>\history: work on that checkout's log (its BEST_NET.txt and
# match folders too), e.g. from a separate worktree.
if ($HistoryDir) {
    New-Item -ItemType Directory -Force -Path $HistoryDir | Out-Null
    $here = Split-Path -Parent (Resolve-Path $HistoryDir).Path
}
$repo = (Resolve-Path (Join-Path $here "..\..")).Path
$historyDir = Join-Path $here "history"
New-Item -ItemType Directory -Force -Path $historyDir | Out-Null
$csv = Join-Path $historyDir "ELO-HISTORY.csv"
$txt = Join-Path $historyDir "ELO-HISTORY.txt"
$columns = @("Id", "Date", "Kind", "What", "Baseline", "TC", "Games", "Score", "Elo", "Verdict", "Status", "Note")

$decided = '^(kept|dropped|merged|parked)'

function Load-Log {
    $rows = @()
    if (Test-Path $csv) { $rows = @(Import-Csv $csv) }
    if (Test-Path $seed) {
        $byId = @{}
        foreach ($r in $rows) { $byId[$r.Id] = $r }
        foreach ($s in Import-Csv $seed) {
            if (-not $byId.ContainsKey($s.Id)) { $rows += $s; continue }
            # The same match already in the log, e.g. found by -Scan as "undecided":
            # a decision in the seed (kept by hand, dropped, parked) wins.
            $r = $byId[$s.Id]
            if ($s.Status -match $decided -and $r.Status -notmatch $decided) {
                $r.Status = $s.Status
                if ($s.Note) { $r.Note = $s.Note }
            }
        }
    }
    return $rows
}

# Digits of a calibration's rating and margin ("CCRL 3179 +/- 26" -> "3179/26").
function Calibration-Key($row) {
    if ($row.Elo -match '(\d{3,4})\s*\+/-\s*(\d+)') { return "$($Matches[1])/$($Matches[2])|$($row.TC)" }
    return "id:" + $row.Id
}

# One row per calibration: the seed's copy, a -Scan of the results file and the
# calibration script's own entry are the same measurement. The row with the
# real time (not the seed's) stays; a fuller description or note is kept.
function Merge-Calibrations($rows) {
    $groups = [ordered]@{}
    $others = @()
    foreach ($r in $rows) {
        if ($r.Kind -ne "calibration") { $others += $r; continue }
        $k = Calibration-Key $r
        if (-not $groups.Contains($k)) { $groups[$k] = @() }
        $groups[$k] += $r
    }
    foreach ($k in $groups.Keys) {
        $g = @($groups[$k])
        if ($g.Count -eq 1) { $others += $g[0]; continue }
        $real = @($g | Where-Object { $_.Id -notlike "seed-*" -and $_.Note -notmatch 'date approximate' } | Sort-Object Date)
        $base = if ($real) { $real[0] } else { $g[0] }
        foreach ($x in $g) {
            if ($x -eq $base) { continue }
            if ($x.What.Length -gt $base.What.Length) { $base.What = $x.What }
            if ($x.Games -and -not $base.Games) { $base.Games = $x.Games }
            if ($x.Note -and ($x.Note -ne "found by -Scan") -and ($base.Note -eq "found by -Scan" -or -not $base.Note)) { $base.Note = $x.Note }
        }
        $others += $base
    }
    return $others
}

# A net made the best by hand (pack\BEST_NET.txt, newer than the overnight
# queue's choice) counts as kept: its newest match as the new net is marked
# "kept (by hand)" unless that match already has a decision.
function Mark-HandPromotion($rows) {
    $hand = Join-Path $here "BEST_NET.txt"
    if (-not (Test-Path $hand)) { return $rows }
    $queue = Join-Path $repo "coach4\trainer\overnight\BEST_NET.txt"
    if ((Test-Path $queue) -and ((Get-Item $queue).LastWriteTime -gt (Get-Item $hand).LastWriteTime)) { return $rows }
    $p = (Get-Content $hand | Select-Object -First 1)
    if (-not $p) { return $rows }
    $leaf = Split-Path -Leaf $p.Trim()
    if (-not $leaf) { return $rows }
    $mine = @($rows | Where-Object { $_.Kind -like "net*" -and $_.What -like "*net $leaf*" } | Sort-Object Date -Descending)
    if (-not $mine) { return $rows }
    if ($mine | Where-Object { $_.Status -match '^(kept|merged)' }) { return $rows }
    $top = $mine[0]
    if ($top.Status -notmatch $decided) {
        $top.Status = "kept (by hand)"
        $top.Note = "promoted by hand (pack\BEST_NET.txt)" + $(if ($top.Note) { "; " + $top.Note } else { "" })
    }
    return $rows
}

function Save-Log($rows) {
    $rows = Merge-Calibrations @($rows)
    $rows = Mark-HandPromotion @($rows)
    $rows = @($rows | Select-Object $columns | Sort-Object Date, Id)
    $rows | Export-Csv -NoTypeInformation -Path "$csv.tmp"
    if (Test-Path $csv) { [IO.File]::Replace("$csv.tmp",$csv,"$csv.bak") }
    else { [IO.File]::Move("$csv.tmp",$csv) }
    Write-Summary $rows
}

function Set-Row($rows, $row) {
    $out = @()
    $found = $false
    foreach ($r in $rows) {
        if ($r.Id -eq $row.Id) {
            # A re-read of the same match keeps a decision already made.
            if ($r.Status -match $decided -and $row.Status -notmatch $decided) { $row.Status = $r.Status }
            if ($r.Note -and -not $row.Note) { $row.Note = $r.Note }
            $out += $row; $found = $true
        } else { $out += $r }
    }
    if (-not $found) { $out += $row }
    return $out
}

function Short-Options([string]$options) {
    $parts = @()
    $tunes = 0
    foreach ($o in ($options -split ';')) {
        $o = $o.Trim()
        if (-not $o) { continue }
        if ($o -match '^EvalFile=(.+)$') { $parts += "net " + (Split-Path -Leaf $Matches[1]) }
        elseif ($o -match '^Tune_') { $tunes++ }
        else { $parts += $o }
    }
    if ($tunes) { $parts += "$tunes tuned search settings" }
    return ($parts -join ", ")
}

function Get-Kind([string]$id, [string]$folder) {
    if ($id -like "tune_*") { return "search tune" }
    if ($id -like "clocklead_*") { return "option: clock-lead" }
    if ($id -like "gauntlet_*") { return "gauntlet match" }
    if ($id -like "calib_*") { return "calibration match" }
    if ($id -like "net_*_vs_*") { return "net vs net" }
    if ($folder -match '[\\/]overnight[\\/]matches') { return "net (overnight)" }
    if ($id -match 'nnue|310|300') { return "net vs release" }
    return "pack"
}

function Get-Status([string]$verdict, [string]$kind, [string]$games = "") {
    if ($kind -eq "calibration match") { return "calibration match" }
    if ($kind -eq "gauntlet match") { return "part of a gauntlet" }
    if ($verdict -match '^PASS') { return "passed (not yet kept)" }
    if ($verdict -match '^REJECT') { return "dropped" }
    if ($verdict -match '^UNDECIDED') {
        # The cap reached with no SPRT decision: not a pass, not a reject.
        if ($games -match '^\d+$') { return "undecided at the cap (" + ([int]$games).ToString("N0", [Globalization.CultureInfo]::InvariantCulture) + " games)" }
        return "undecided at the cap"
    }
    if ($verdict -match '^NEAR MISS') { return "near miss" }
    return ""
}

function Read-Match([string]$folder) {
    $sum = Join-Path $folder "SUMMARY.txt"
    if (-not (Test-Path $sum)) { return $null }
    $s = @(Get-Content $sum)
    if ($s.Count -lt 4 -or $s[3] -match '^Not finished') { return $null }
    $rowId = Split-Path -Leaf $folder
    $what = ""; $base = ""; $tcText = ""
    if ($s[0] -match '^Coach (?:3 )?pack: (.+?) \((.*)\) vs (.+?) \((.*)\) at (\S+)\s*$') {
        $what = "$($Matches[1])" + $(if ($Matches[2]) { " (" + (Short-Options $Matches[2]) + ")" } else { "" })
        $base = "$($Matches[3])" + $(if ($Matches[4]) { " (" + (Short-Options $Matches[4]) + ")" } else { "" })
        $tcText = $Matches[5]
    }
    $g = ""; $score = ""; $elo = ""
    if ($s[1] -match 'Games: (\d+), .* score ([\d.]+)%') { $g = $Matches[1]; $score = "$($Matches[2])%" }
    if ($s[2] -match 'Elo:\s*(-?[\d.]+)\s*\+/-\s*([\d.]+)') {
        $e = [double]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture)
        $elo = [string]::Format([Globalization.CultureInfo]::InvariantCulture, "{0}{1:0.0} +/- {2}", $(if ($e -ge 0) { "+" } else { "" }), $e, $Matches[2])
    }
    $kind = Get-Kind $rowId $folder
    $note = ""
    $flag = $s | Where-Object { $_ -match '^TIME FORFEIT FLAG: Coach lost (\d+)' } | Select-Object -First 1
    if ($flag -and $flag -match '^TIME FORFEIT FLAG: Coach lost (\d+)') { $note = "flagged: Coach lost $($Matches[1]) game(s) on time" }
    return [pscustomobject]@{
        Id = $rowId; Date = (Get-Item $sum).LastWriteTime.ToString("yyyy-MM-dd HH:mm"); Kind = $kind
        What = $what; Baseline = $base; TC = $tcText; Games = $g; Score = $score; Elo = $elo
        Verdict = $s[3]; Status = (Get-Status $s[3] $kind $g); Note = $note
    }
}

function Read-Calibration([string]$file) {
    $lines = @(Get-Content $file)
    $est = $lines | Where-Object { $_ -match '^Combined estimate: (\d+) \+/- (\d+) \(95%\), from (\d+) games' } | Select-Object -First 1
    if (-not $est) { return $null }
    $null = $est -match '^Combined estimate: (\d+) \+/- (\d+) \(95%\), from (\d+) games'
    $r = $Matches[1]; $pm = $Matches[2]; $n = $Matches[3]
    $netLine = $lines | Where-Object { $_ -match '^Net: (.+)$' } | Select-Object -First 1
    $netText = if ($netLine -and $netLine -match '^Net: (.+)$') { "net " + (Split-Path -Leaf $Matches[1].Trim()) } else { "Coach 4.0" }
    $tcText = if ((Split-Path -Leaf $file) -match 'CALIBRATION-RESULTS-(\d+)p(\d+)') { "$($Matches[1])+0.$($Matches[2].TrimStart('0'))" } else { "" }
    $date = (Get-Item $file).LastWriteTime
    return [pscustomobject]@{
        Id = "calibration-" + $date.ToString("yyyyMMdd-HHmm"); Date = $date.ToString("yyyy-MM-dd HH:mm"); Kind = "calibration"
        What = $netText; Baseline = "CCRL Blitz ladder"; TC = $tcText
        Games = $n; Score = ""; Elo = "CCRL $r +/- $pm"; Verdict = "estimate"; Status = "measured"; Note = "found by -Scan"
    }
}

function Get-BestNet {
    $choices = @()
    foreach ($f in @((Join-Path $repo "coach4\trainer\overnight\BEST_NET.txt"), (Join-Path $here "BEST_NET.txt"))) {
        if (Test-Path $f) {
            $p = (Get-Content $f | Select-Object -First 1)
            if ($p) { $choices += [pscustomobject]@{ Path = $p.Trim(); Time = (Get-Item $f).LastWriteTime } }
        }
    }
    if (-not $choices) { return "" }
    return ($choices | Sort-Object Time -Descending | Select-Object -First 1).Path
}

function Write-Summary($rows) {
    $lines = @("Coach Elo history, updated $(Get-Date -Format 'yyyy-MM-dd HH:mm')", "")
    $best = Get-BestNet
    $lines += "Best net now: " + $(if ($best) { Split-Path -Leaf $best } else { "(no BEST_NET.txt found)" })
    $cal = @($rows | Where-Object { $_.Kind -eq "calibration" } | Sort-Object Date -Descending)
    if ($cal) { $lines += "Latest calibration: $($cal[0].Elo) at $($cal[0].TC), $($cal[0].Date.Substring(0, 10)) ($($cal[0].What))" }
    $lines += ""
    $lines += "Gains kept (newest first):"
    $keptRows = @($rows | Where-Object { $_.Status -match '^(kept|merged)' } | Sort-Object Date -Descending)
    if ($keptRows) {
        foreach ($r in $keptRows) {
            $lines += ("  {0}  {1}: {2} vs {3}, {4}{5}" -f $r.Date.Substring(0, 10), $r.What, $(if ($r.Elo) { $r.Elo + " Elo" } else { "no Elo figure" }), $r.Baseline,
                $(if ($r.TC) { $r.TC } else { "time control not recorded" }), $(if ($r.Note) { " (" + $r.Note + ")" } else { "" }))
        }
    } else { $lines += "  none yet" }
    $lines += ""
    $lines += "Every test (newest first):"
    $lines += ($rows | Sort-Object Date -Descending | Format-Table -AutoSize Date, Kind, What, Baseline, TC, Games, Score, Elo, Status |
        Out-String -Width 260).TrimEnd()
    Set-Content -Path "$txt.tmp" -Value $lines
    if (Test-Path $txt) { [IO.File]::Replace("$txt.tmp",$txt,"$txt.bak") }
    else { [IO.File]::Move("$txt.tmp",$txt) }
}

# Prints the summary up to the full list of tests (that list stays in the file).
function Show-Summary {
    if (-not (Test-Path $txt)) { return }
    $all = @(Get-Content $txt)
    $cut = [array]::IndexOf($all, "Every test (newest first):")
    if ($cut -gt 0) { $all = $all[0..($cut - 1)] }
    Write-Host ""
    $all | ForEach-Object { Write-Host $_ -ForegroundColor Cyan }
    Write-Host "Every test, and this summary: $txt" -ForegroundColor Cyan
}

$rows = Load-Log

if ($FromMatch) {
    $row = Read-Match $FromMatch
    if ($row) {
        $rows = Set-Row $rows $row
        if ($Note -and -not ([string]$row.Note).Contains($Note)) {
            $row.Note = $(if ($row.Note) { "$($row.Note); " } else { "" }) + $Note
        }
        Save-Log $rows
        if (-not $Quiet) { Show-Summary }
    }
    return
}

# One row given in full (a gauntlet's combined result, for example).
if ($AddRow) {
    if (-not $Id) { throw "Give -Id for the row." }
    $row = [pscustomobject]@{
        Id = $Id; Date = (Get-Date).ToString("yyyy-MM-dd HH:mm"); Kind = $Kind; What = $What; Baseline = $Baseline; TC = $TC
        Games = $Games; Score = $Score; Elo = $EloText; Verdict = $Verdict; Status = $Status; Note = $Note
    }
    $rows = Set-Row $rows $row; Save-Log $rows
    if (-not $Quiet) { Show-Summary }
    return
}

if ($Calibration) {
    $date = Get-Date
    $row = [pscustomobject]@{
        Id = "calibration-" + $date.ToString("yyyyMMdd-HHmm"); Date = $date.ToString("yyyy-MM-dd HH:mm"); Kind = "calibration"
        What = $(if ($Net) { "net " + (Split-Path -Leaf $Net) } else { "Coach 4.0" }); Baseline = "CCRL Blitz ladder"; TC = $TC
        Games = $Games; Score = ""; Elo = "CCRL $Rating +/- $ErrorMargin"; Verdict = "estimate"; Status = "measured"; Note = $Note
    }
    $rows = Set-Row $rows $row; Save-Log $rows
    if (-not $Quiet) { Show-Summary }
    return
}

if ($Kept -or $Dropped) {
    if (-not $Id) { throw "Give -Id (the match folder name, as in ELO-HISTORY.csv)." }
    $hit = $rows | Where-Object { $_.Id -eq $Id }
    if (-not $hit) { throw "No entry $Id in $csv. Run with -Scan first." }
    foreach ($r in $rows) {
        if ($r.Id -eq $Id) {
            $r.Status = if ($Kept -and $SoftPass) { "kept (soft pass)" } elseif ($Kept) { "kept" } else { "dropped" }
            if ($Note) { $r.Note = $Note }
        }
    }
    Save-Log $rows
    if (-not $Quiet) { Show-Summary }
    return
}

# A readable name for a net file: a checkpoint's quantised.bin is named by its
# folder (the run id), always with its short SHA.
function Get-NetLabel([string]$path, [string]$sha) {
    $leaf = Split-Path -Leaf $path
    if ($leaf -eq "quantised.bin") { $leaf = Split-Path -Leaf (Split-Path -Parent $path) }
    return "$leaf (net-$($sha.Substring(0, 12)))"
}

if ($Amend) {
    if (-not $Net -or -not (Test-Path $Net -PathType Leaf)) { throw "Give -Net with the promoted net file." }
    $Net = (Resolve-Path $Net).Path
    $sha = (Get-FileHash -Algorithm SHA256 $Net).Hash.ToLower()
    $hit = $rows | Where-Object { $_.Id -like "promote-$($sha.Substring(0, 12))-*" } | Sort-Object Date -Descending | Select-Object -First 1
    if (-not $hit) { throw "No hand promotion of net-$($sha.Substring(0, 12)) in $csv." }
    $hit.What = "net " + (Get-NetLabel $Net $sha)
    if ($TC) { $hit.TC = $TC }
    if ($Games) { $hit.Games = $Games }
    if ($Score) { $hit.Score = $Score }
    if ($EloText) { $hit.Elo = $EloText }
    if ($Verdict) { $hit.Verdict = $Verdict }
    if ($Note) { $hit.Note = $Note }
    Save-Log $rows
    Write-Host "Corrected $($hit.Id)." -ForegroundColor Green
    if (-not $Quiet) { Show-Summary }
    return
}

if ($Promote) {
    if (-not $Net -or -not (Test-Path $Net -PathType Leaf)) { throw "Give -Net with the net file to make the best." }
    $Net = (Resolve-Path $Net).Path
    $sha = (Get-FileHash -Algorithm SHA256 $Net).Hash.ToLower()
    $previous = Get-BestNet
    Set-Content -Path (Join-Path $here "BEST_NET.txt") -Value $Net
    $leaf = Split-Path -Leaf $Net
    # The newest finished test of this net, for its result.
    $last = $rows | Where-Object { $_.What -like "*$leaf*" -or $_.What -like "*$($sha.Substring(0, 8))*" } |
        Where-Object { $_.Kind -ne "calibration match" } | Sort-Object Date -Descending | Select-Object -First 1
    $date = Get-Date
    $row = [pscustomobject]@{
        Id = "promote-" + $sha.Substring(0, 12) + "-" + $date.ToString("yyyyMMdd-HHmm"); Date = $date.ToString("yyyy-MM-dd HH:mm")
        Kind = "net (promoted by hand)"; What = "net " + (Get-NetLabel $Net $sha)
        Baseline = $(if ($previous) { "net " + (Split-Path -Leaf $previous) } else { "" })
        TC = $(if ($TC) { $TC } elseif ($last) { $last.TC } else { "" }); Games = $(if ($Games) { $Games } elseif ($last) { $last.Games } else { "" })
        Score = $(if ($Score) { $Score } elseif ($last) { $last.Score } else { "" }); Elo = $(if ($EloText) { $EloText } elseif ($last) { $last.Elo } else { "" })
        Verdict = $(if ($Verdict) { $Verdict } elseif ($last) { $last.Verdict } else { "" }); Status = "kept (by hand)"
        Note = $(if ($Note) { $Note } elseif ($last) { "result from $($last.Id)" } else { "no logged test found for this net" })
    }
    $rows = Set-Row $rows $row; Save-Log $rows
    Write-Host "Best net is now $Net (pack\BEST_NET.txt)." -ForegroundColor Green
    Show-Summary
    return
}

if ($Scan) {
    $added = 0
    $folders = @()
    foreach ($root in @((Join-Path $here "matches"), (Join-Path $here "calibration\matches"), (Join-Path $repo "coach4\trainer\overnight\matches"))) {
        if (Test-Path $root) { $folders += Get-ChildItem -Path $root -Directory -ErrorAction SilentlyContinue }
    }
    foreach ($f in $folders) {
        $row = Read-Match $f.FullName
        if (-not $row) { continue }
        if (-not ($rows | Where-Object { $_.Id -eq $row.Id })) { $added++ }
        $rows = Set-Row $rows $row
    }
    foreach ($c in Get-ChildItem -Path (Join-Path $here "calibration") -Filter "CALIBRATION-RESULTS-*.txt" -ErrorAction SilentlyContinue) {
        $row = Read-Calibration $c.FullName
        if (-not $row) { continue }
        # The same rating already logged (seed or the calibration script) is merged
        # into one row by Save-Log, which keeps this file's real time.
        $key = Calibration-Key $row
        if (-not ($rows | Where-Object { $_.Kind -eq "calibration" -and (Calibration-Key $_) -eq $key })) { $added++ }
        $rows = Set-Row $rows $row
    }
    # The overnight queue's promotions: its results.csv marks the nets it kept.
    $results = Join-Path $repo "coach4\trainer\overnight\results.csv"
    if (Test-Path $results) {
        foreach ($r in Import-Csv $results) {
            if ($r.Best -ne "yes") { continue }
            foreach ($x in $rows) {
                if ($x.Id -like "$($r.Net)_vs_*" -and $x.Status -notmatch $decided) { $x.Status = "kept"; $x.Note = "promoted by the overnight queue" }
            }
        }
    }
    Save-Log $rows
    Write-Host "Scan: $added new entries from $($folders.Count) match folders." -ForegroundColor Green
    Show-Summary
    return
}

Save-Log $rows
Show-Summary
