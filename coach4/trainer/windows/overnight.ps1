<#
Coach 4.0 overnight queue: trains each net in queue.txt, checks it, and plays
it against the best net so far, with no questions asked. Start it with
OVERNIGHT.cmd (double-click), or schedule it with SCHEDULE_OVERNIGHT.cmd.

For each "net" line of queue.txt:
1. Train it (skipped if its last checkpoint exists; resumed from the newest
   checkpoint if a run was stopped).
2. Check it: Coach's integer score must be within 2 cp of the rounded float
   net, and the float net in raw.bin must match bullet's own score. A net
   that fails is logged and not played.
3. Play it against the best net at 8+0.1 with an SPRT (fastchess, 8moves_v3),
   at most 4,000 games.
   Only an SPRT pass (H1) makes it the best net, so later nets face it, or a
   soft pass: undecided at the game cap with LLR 1 or more (Sir, Dec 21). With
   no sprt line, the 3.x rule applies and needs at least 1,500 games.
4. Write a row to OVERNIGHT-RESULTS.txt next to this script.

Everything the queue writes is in trainer\overnight\ (its own engine, nets,
best net and matches) and trainer\checkpoints\. It only reads coach4\pack, so
a match started from there is left alone. Training and the queue's own
matches both wait until no other fastchess is running, so a net never trains
beside a match (set train_beside_match yes in queue.txt to allow it).
A net that hits an error is marked and the queue goes on with the next one.
The PC is kept awake while it runs.
#>
param(
    [string]$Queue = "",
    [switch]$Check
)

$ErrorActionPreference = "Stop"
$windows = Split-Path -Parent $MyInvocation.MyCommand.Path
$trainer = (Resolve-Path (Join-Path $windows "..")).Path
$repo = (Resolve-Path (Join-Path $trainer "..\..")).Path
$coach3 = Join-Path $repo "coach3"
$pack = Join-Path $repo "coach4\pack"
$work = Join-Path $trainer "overnight"
$logs = Join-Path $work "logs"
$nets = Join-Path $work "nets"
$matchRoot = Join-Path $work "matches"
New-Item -ItemType Directory -Force -Path $work, $logs, $nets, $matchRoot | Out-Null
if (-not $Queue) { $Queue = Join-Path $windows "queue.txt" }
$resultsTxt = Join-Path $windows "OVERNIGHT-RESULTS.txt"
$resultsCsv = Join-Path $work "results.csv"
$bestFile = Join-Path $work "BEST_NET.txt"
$fens = Join-Path $windows "check-fens.txt"
$inv = [Globalization.CultureInfo]::InvariantCulture

Start-Transcript -Path (Join-Path $logs ("overnight-" + (Get-Date -Format "yyyyMMdd-HHmmss") + ".log")) | Out-Null

function Say([string]$text, [string]$color = "Gray") {
    Write-Host ("[{0}] {1}" -f (Get-Date -Format "HH:mm:ss"), $text) -ForegroundColor $color
}

# ---- Settings: settings.cmd (DATA, THREADS) and queue.txt ----
$settings = @{}
foreach ($line in Get-Content (Join-Path $windows "settings.cmd")) {
    if ($line -match '^\s*set\s+"([A-Z0-9_]+)=(.*)"\s*$') { $settings[$Matches[1]] = $Matches[2] }
}
$config = @{
    tc = "8+0.1"; concurrency = "18"; max_pairs = "2000"
    sprt = "elo0=0 elo1=10 alpha=0.05 beta=0.05"; stop_new_after = ""; threads = $settings["THREADS"]
    train_beside_match = "no"
}
# A bad value is reported and the last good one kept.
function Test-Setting([string]$key, [string]$value) {
    switch ($key) {
        "tc" { return $value -match '^\d+(\.\d+)?\+\d+(\.\d+)?$' }
        "concurrency" { return ($value -match '^\d+$') -and [int]$value -ge 1 -and [int]$value -le 64 }
        "max_pairs" { return ($value -match '^\d+$') -and [int]$value -ge 1 }
        "sprt" { return ($value -eq "") -or ($value -match '^elo0=-?[\d.]+\s+elo1=-?[\d.]+\s+alpha=[\d.]+\s+beta=[\d.]+(\s+model=\w+)?$') }
        "stop_new_after" { return ($value -eq "") -or ($value -match '^([01]\d|2[0-3]):[0-5]\d$') }
        "train_beside_match" { return $value -in @("yes", "no") }
        default { return $true }
    }
}
function Set-Setting([string]$key, [string]$value) {
    if (Test-Setting $key $value) { $config[$key] = $value }
    else { Write-Host "queue.txt: '$key $value' is not valid; keeping '$($config[$key])'." -ForegroundColor Red }
}
$jobs = @()
if (-not (Test-Path $Queue)) { throw "No queue file at $Queue" }
foreach ($raw in Get-Content $Queue) {
    $line = ($raw -replace '#.*$', '').Trim()
    if (-not $line) { continue }
    $parts = $line -split '\s+'
    if ($parts[0] -eq "net") {
        if ($parts.Count -lt 6) { throw "queue.txt: a net line needs id, width, QB, superbatches, WDL: $raw" }
        $data = if ($parts.Count -ge 7) { $parts[6] } else { "default" }
        if ($data -eq "default") { $data = $settings["DATA"] }
        $jobs += [pscustomobject]@{
            Id = $parts[1]; Hidden = [int]$parts[2]; Qb = [int]$parts[3]
            Superbatches = [int]$parts[4]; Wdl = $parts[5]; Data = $data
        }
    } else {
        Set-Setting $parts[0] (($parts | Select-Object -Skip 1) -join " ")
    }
}
if (-not $jobs) { throw "queue.txt has no net lines." }

# Match settings are read again before each match, so a change to tc,
# concurrency, max_pairs or sprt in queue.txt applies from the next match.
function Update-MatchConfig {
    foreach ($raw in Get-Content $Queue) {
        $line = ($raw -replace '#.*$', '').Trim()
        if (-not $line) { continue }
        $parts = $line -split '\s+'
        if ($parts[0] -in @("tc", "concurrency", "max_pairs", "sprt", "train_beside_match")) {
            Set-Setting $parts[0] (($parts | Select-Object -Skip 1) -join " ")
        }
    }
}

# ---- Keep the PC awake (released when this script ends) ----
Add-Type -Namespace Coach -Name Power -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern uint SetThreadExecutionState(uint flags);
'@
$ES_CONTINUOUS = [uint32]2147483648
$ES_SYSTEM_REQUIRED = [uint32]1

function Find-File([string]$name) {
    foreach ($root in @($pack, (Split-Path -Parent $pack), $repo)) {
        foreach ($sub in @("", "fastchess", "books", "tools")) {
            $p = if ($sub) { Join-Path (Join-Path $root $sub) $name } else { Join-Path $root $name }
            if (Test-Path $p -PathType Leaf) { return (Resolve-Path $p).Path }
        }
    }
    # The packs already played know where it is.
    foreach ($cfg in Get-ChildItem -Path (Join-Path $pack "matches") -Filter config.json -Recurse -ErrorAction SilentlyContinue) {
        $text = Get-Content $cfg.FullName -Raw
        $hits = [regex]::Matches($text, '"([^"]*' + [regex]::Escape($name) + ')"')
        foreach ($h in $hits) {
            $p = $h.Groups[1].Value.Replace('\\', '\')
            if (Test-Path $p -PathType Leaf) { return (Resolve-Path $p).Path }
        }
    }
    $cmd = Get-Command $name -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd) { return $cmd.Source }
    foreach ($dir in @((Join-Path $env:USERPROFILE "Desktop"), (Join-Path $env:USERPROFILE "OneDrive\Desktop"),
            (Join-Path $env:USERPROFILE "Downloads"), (Join-Path $env:USERPROFILE "Documents"),
            "C:\fastchess", "C:\chess", "G:\")) {
        if (-not (Test-Path $dir -PathType Container)) { continue }
        $hit = Get-ChildItem -Path $dir -Filter $name -Recurse -Depth 4 -File -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($hit) { return $hit.FullName }
    }
    return $null
}

function Get-Sha([string]$path) { (Get-FileHash -Algorithm SHA256 $path).Hash.ToLower() }

function Keep-Net([string]$path) {
    $sha = Get-Sha $path
    $copy = Join-Path $nets ("net-" + $sha.Substring(0, 12) + ".bin")
    if (-not (Test-Path $copy)) { Copy-Item $path $copy }
    return [pscustomobject]@{ Path = $copy; Sha = $sha; Source = $path }
}

function Set-Best($net, [string]$note) {
    Set-Content -Path $bestFile -Value @($net.Path, "SHA-256: $($net.Sha)", "From: $($net.Source)", $note)
    Say "Best net is now $($net.Source)" Green
}

# The best net to start from: the newer of the queue's own BEST_NET.txt and
# coach4\pack\BEST_NET.txt (the net you chose there), else the newest net
# that passed a net-against-net pack, else the first net.
function Get-StartBest {
    $packBest = Join-Path $pack "BEST_NET.txt"
    $chosen = @()
    foreach ($f in @($bestFile, $packBest)) {
        if (-not (Test-Path $f)) { continue }
        $p = (Get-Content $f | Select-Object -First 1).Trim()
        if ($p -and (Test-Path $p)) { $chosen += [pscustomobject]@{ Path = $p; Time = (Get-Item $f).LastWriteTime; File = $f } }
    }
    if ($chosen) {
        $pick = $chosen | Sort-Object Time -Descending | Select-Object -First 1
        if ($pick.File -eq $bestFile) { return [pscustomobject]@{ Path = $pick.Path; Sha = (Get-Sha $pick.Path); Source = $pick.Path } }
        $net = Keep-Net $pick.Path
        Set-Best $net "Start of the queue (from coach4\pack\BEST_NET.txt)"
        return $net
    }
    $candidates = @()
    foreach ($sum in Get-ChildItem -Path (Join-Path $pack "matches") -Filter SUMMARY.txt -Recurse -ErrorAction SilentlyContinue) {
        $lines = Get-Content $sum.FullName
        # A pass is an SPRT pass, or with no SPRT the 3.x rule at 1,500 games
        # or more. Older summaries said PASS for an SPRT undecided at the cap.
        $verdict = $lines | Where-Object { $_ -match '^(PASS|NEAR MISS|REJECT|UNDECIDED|Not finished)' } | Select-Object -First 1
        $ok = $verdict -match '^PASS: SPRT accepted H1'
        if (-not $ok -and $verdict -match '^PASS') {
            $set = Join-Path $sum.DirectoryName "settings.txt"
            $games = ($lines | Where-Object { $_ -match '^Games: (\d+)' } | Select-Object -First 1) -replace '^Games: (\d+).*$', '$1'
            $ok = (Test-Path $set) -and ((Get-Content $set) -contains "sprt: ") -and $games -and [int]$games -ge 1500
        }
        if (-not $ok) { continue }
        if ($lines[0] -match '^Coach (3 )?pack: new-\S+ \(EvalFile=(.+?)\) vs best-') {
            $p = $Matches[2]
            if (Test-Path $p) { $candidates += [pscustomobject]@{ Path = $p; Time = $sum.LastWriteTime } }
        }
    }
    if ($candidates) {
        $pick = $candidates | Sort-Object Time -Descending | Select-Object -First 1
        $net = Keep-Net $pick.Path
        Set-Best $net "Start of the queue (from coach4\pack)"
        return $net
    }
    $first = Join-Path $trainer "checkpoints\coach4-768x256-40\quantised.bin"
    if (Test-Path $first) {
        $net = Keep-Net $first
        Set-Best $net "Start of the queue (the first net)"
        return $net
    }
    throw "No best net found. Put its path on the first line of $bestFile."
}

function Load-Results {
    if (Test-Path $resultsCsv) { return @(Import-Csv $resultsCsv) }
    return @()
}

function Save-Result($row) {
    $columns = @("Net", "Width", "QB", "SB", "WDL", "TrainMin", "Check", "Gap", "Games", "Score", "Elo", "Lost", "Verdict", "Best")
    $all = @(@(Load-Results | Where-Object { $_.Net -ne $row.Net }) + $row | Select-Object $columns)
    $all | Export-Csv -NoTypeInformation -Path $resultsCsv
    $lines = @(
        "Coach 4.0 overnight results, updated $(Get-Date -Format 'yyyy-MM-dd HH:mm')",
        "Match: new net against the best net so far, $($config['tc']), SPRT $($config['sprt']) (normalized Elo), at most $(2 * [int]$config['max_pairs']) games.",
        "Only an SPRT pass makes a net the best. Undecided at the cap: no change.",
        "Check: Coach vs rounded net (must be under 2 cp); gap: mean float-to-Coach gap from rounding.",
        "Lost: games lost on time (t) and by a crash (c), both engines together.",
        ""
    )
    $lines += ($all | Format-Table -AutoSize Net, Width, QB, SB, WDL, TrainMin, Check, Gap, Games, Score, Elo, Lost, Verdict, Best |
        Out-String -Width 220).TrimEnd()
    $best = Get-Content $bestFile -ErrorAction SilentlyContinue
    if ($best) { $lines += ""; $lines += "Best net now: " + ($best[2] -replace '^From: ', ''); $lines += $best[1] }
    Set-Content -Path $resultsTxt -Value $lines
}

function Invoke-Logged([string]$exe, [string[]]$arguments, [string]$log) {
    $ErrorActionPreference = "Continue"
    & $exe @arguments 2>&1 | ForEach-Object { "$_" } | Tee-Object -FilePath $log -Append | Out-Host
    $code = $LASTEXITCODE
    $ErrorActionPreference = "Stop"
    return $code
}

function Build([string]$dir, [string[]]$cargoArgs, [string]$what) {
    Say "Building $what ..." Cyan
    Push-Location $dir
    try {
        $code = Invoke-Logged "cargo" $cargoArgs (Join-Path $logs "build.log")
        if ($code -ne 0) { throw "Building $what failed (see $logs\build.log)" }
    } finally { Pop-Location }
}

# ---- Before anything: everything must be there ----
Say "Checking setup ..." Cyan
foreach ($j in $jobs) {
    foreach ($f in ($j.Data -split '\+')) {
        if (-not (Test-Path $f.Trim() -PathType Leaf)) { throw "Data file for $($j.Id) not found: $f" }
    }
    if ($j.Hidden % 16 -ne 0) { throw "Width of $($j.Id) must be a multiple of 16" }
}
$fastchess = Find-File "fastchess.exe"
if (-not $fastchess) { throw "fastchess.exe not found. Put it in coach4\pack." }
$book = Find-File "8moves_v3.pgn"
if (-not $book) { throw "8moves_v3.pgn not found. Put it in coach4\pack." }
Say "fastchess: $fastchess"
Say "book: $book"
Build $trainer @("build", "--release", "--features", "cuda") "the trainer (CUDA)"
$trainerExe = Join-Path $trainer "target\release\coach4-trainer.exe"
$saved = $env:RUSTFLAGS
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
try {
    Build $coach3 @("build", "--release", "--locked", "--bin", "coach2-uci", "--bin", "coach4-nnue-quant",
        "--features", "coach3-corrhist,coach4-nnue", "--target-dir", (Join-Path $work "build")) "Coach with net support"
} finally { $env:RUSTFLAGS = $saved }
$engine = Join-Path $work "coach4-nnue.exe"
Copy-Item -Force (Join-Path $work "build\release\coach2-uci.exe") $engine
$quantTool = Join-Path $work "build\release\coach4-nnue-quant.exe"
Say ("Queue: " + (($jobs | ForEach-Object { $_.Id }) -join ", ")) Cyan
if ($Check) { Say "Setup is fine (check only, nothing started)." Green; Stop-Transcript | Out-Null; exit 0 }

[Coach.Power]::SetThreadExecutionState($ES_CONTINUOUS -bor $ES_SYSTEM_REQUIRED) | Out-Null
try {
    $best = $null
    # stop_new_after HH:mm: no new net starts after that time (the next
    # morning if that time has already passed today).
    $deadline = $null
    if ($config['stop_new_after']) {
        $deadline = (Get-Date).Date + [datetime]::ParseExact($config['stop_new_after'], "HH:mm", $inv).TimeOfDay
        if ($deadline -le (Get-Date)) { $deadline = $deadline.AddDays(1) }
        Say "No new net starts after $($deadline.ToString('ddd HH:mm'))."
    }

    foreach ($j in $jobs) {
        $row = [pscustomobject]@{ Net = $j.Id; Width = $j.Hidden; QB = $j.Qb; SB = $j.Superbatches; WDL = $j.Wdl
            TrainMin = ""; Check = ""; Gap = ""; Games = ""; Score = ""; Elo = ""; Lost = ""; Verdict = ""; Best = "no" }
        $old = Load-Results | Where-Object { $_.Net -eq $j.Id } | Select-Object -First 1
        if ($old -and $old.Verdict -and $old.Verdict -notmatch '^(not finished|stopped|not started|training failed|check failed to run|error)') {
            Say "$($j.Id): already done ($($old.Verdict)), skipping." Gray
            continue
        }
        if ($deadline -and (Get-Date) -gt $deadline) {
            $row.Verdict = "not started (after $($config['stop_new_after']))"
            Save-Result $row; continue
        }

        try {
        # 1. Train. Unless train_beside_match is yes, wait for any other
        # fastchess match first: training slows the games and costs time losses.
        $final = Join-Path $trainer "checkpoints\$($j.Id)-$($j.Superbatches)"
        $clip = [math]::Min(1.98, [math]::Floor(127.0 / $j.Qb * 100) / 100)
        $trainLog = Join-Path $logs "$($j.Id)-train.log"
        if (-not (Test-Path (Join-Path $final "quantised.bin"))) {
            Update-MatchConfig
            while ($config['train_beside_match'] -ne "yes" -and (Get-Process fastchess -ErrorAction SilentlyContinue)) {
                Say "A fastchess match is running; waiting for it to finish before training ..." Yellow
                Start-Sleep -Seconds 300
                Update-MatchConfig
            }
            $args2 = @("train", $j.Data, "--id", $j.Id, "--superbatches", "$($j.Superbatches)",
                "--threads", $config['threads'], "--hidden", "$($j.Hidden)", "--qb", "$($j.Qb)",
                "--l1-clip", $clip.ToString($inv), "--wdl", $j.Wdl, "--out", "checkpoints")
            $done = Get-ChildItem -Path (Join-Path $trainer "checkpoints") -Directory -Filter "$($j.Id)-*" -ErrorAction SilentlyContinue |
                Where-Object { $_.Name -match "^$([regex]::Escape($j.Id))-(\d+)$" -and (Test-Path (Join-Path $_.FullName "quantised.bin")) } |
                ForEach-Object { [int]($_.Name -replace '^.*-', '') } | Sort-Object -Descending | Select-Object -First 1
            if ($done) {
                $args2 += @("--resume", "checkpoints\$($j.Id)-$done", "--start", "$($done + 1)")
                Say "$($j.Id): resuming after superbatch $done" Cyan
            }
            Say "$($j.Id): training (768 -> $($j.Hidden))x2, QB $($j.Qb), output clip $clip, $($j.Superbatches) superbatches, WDL $($j.Wdl)" Cyan
            $t0 = Get-Date
            Push-Location $trainer
            try { $code = Invoke-Logged $trainerExe $args2 $trainLog } finally { Pop-Location }
            $row.TrainMin = [int]((Get-Date) - $t0).TotalMinutes
            if ($code -ne 0 -or -not (Test-Path (Join-Path $final "quantised.bin"))) {
                $row.Verdict = "training failed (see logs\$($j.Id)-train.log)"
                Save-Result $row; continue
            }
            # Which data this net was trained on, for training_totals.py.
            Set-Content -Path (Join-Path $final "training-data.txt") -Value $j.Data
        } else {
            Say "$($j.Id): already trained." Gray
            if ($old) { $row.TrainMin = $old.TrainMin }
        }

        # 2. Check the net.
        $quantLog = Join-Path $logs "$($j.Id)-check.log"
        Remove-Item $quantLog -ErrorAction SilentlyContinue
        Invoke-Logged $quantTool @($final, $fens) $quantLog | Out-Null
        $quant = Get-Content $quantLog
        $worst = ($quant | Select-String 'should be under 2 cp\): ([\d.]+)' | Select-Object -Last 1)
        $mean = ($quant | Select-String 'Coach ([\d.]+) cp$' | Select-Object -Last 1)
        Push-Location $trainer
        try { Invoke-Logged $trainerExe @("eval", $final, $fens) $quantLog | Out-Null } finally { Pop-Location }
        $quant = Get-Content $quantLog
        # Float score from raw.bin (quant tool) against bullet's own (trainer).
        $ours = @{}; $bullets = @{}
        foreach ($l in $quant) {
            $f = $l -split "`t"
            if ($f.Count -eq 5 -and $f[0] -match '^-?[\d.]+$') { $ours[$f[4]] = [double]::Parse($f[0], $inv) }
            elseif ($f.Count -eq 2 -and $f[0] -match '^-?[\d.]+$') { $bullets[$f[1]] = [double]::Parse($f[0], $inv) }
        }
        $floatGap = 0.0
        foreach ($k in $ours.Keys) { if ($bullets.ContainsKey($k)) { $floatGap = [math]::Max($floatGap, [math]::Abs($ours[$k] - $bullets[$k])) } }
        if (-not $worst -or $ours.Count -eq 0 -or $bullets.Count -ne $ours.Count) {
            $row.Check = "error"; $row.Verdict = "check failed to run (see logs\$($j.Id)-check.log)"
            Save-Result $row; continue
        }
        $worstCp = [double]::Parse($worst.Matches[0].Groups[1].Value, $inv)
        $row.Check = "{0:0.00} cp" -f $worstCp
        if ($mean) { $row.Gap = "$($mean.Matches[0].Groups[1].Value) cp" }
        if ($worstCp -gt 2 -or $floatGap -gt 1) {
            $row.Verdict = "check failed: Coach vs rounded {0:0.00} cp, float vs bullet {1:0.00} cp" -f $worstCp, $floatGap
            Save-Result $row; continue
        }

        # 3. Play it against the best net. Training may run beside another
        # match, but a match waits until no other fastchess is running.
        while (Get-Process fastchess -ErrorAction SilentlyContinue) {
            Say "Another fastchess match is running; waiting for it to finish ..." Yellow
            Start-Sleep -Seconds 300
        }
        Update-MatchConfig
        # fastchess or the book may have moved since the start (a cleaned-up
        # Downloads folder, say): look for them again before giving up.
        if (-not (Test-Path $fastchess -PathType Leaf)) {
            $found = Find-File "fastchess.exe"
            if (-not $found) { throw "fastchess.exe is no longer at $fastchess. Put a copy in coach4\pack and run OVERNIGHT.cmd again." }
            $fastchess = $found; Say "fastchess moved; now using $fastchess" Yellow
        }
        if (-not (Test-Path $book -PathType Leaf)) {
            $found = Find-File "8moves_v3.pgn"
            if (-not $found) { throw "8moves_v3.pgn is no longer at $book. Put a copy in coach4\pack and run OVERNIGHT.cmd again." }
            $book = $found; Say "The opening book moved; now using $book" Yellow
        }
        if (-not $best) {
            $best = Get-StartBest
            Say "Starting best net: $($best.Source)" Cyan
        }
        $new = Keep-Net (Join-Path $final "quantised.bin")
        if ($new.Sha -eq $best.Sha) { $row.Verdict = "same file as the best net"; Save-Result $row; continue }
        $tag = "$($j.Id)_vs_$($best.Sha.Substring(0, 8))"
        Say "$($j.Id): playing against the best net ($($best.Source))" Cyan
        $packArgs = @{
            TC = $config['tc']; CandidateExe = $engine; CandidateName = "new-$($j.Id)"; CandidateOption = "EvalFile=$($new.Path)"
            BaselineExe = $engine; BaselineName = "best-$($best.Sha.Substring(0, 8))"; BaselineOption = "EvalFile=$($best.Path)"
            Tag = $tag; Concurrency = [int]$config['concurrency']; Pairs = [int]$config['max_pairs']
            FastChess = $fastchess; Book = $book; Sprt = $config['sprt']; OutRoot = $matchRoot; Unattended = $true; ClockCheck = $true
        }
        $ErrorActionPreference = "Continue"
        & (Join-Path $pack "run_pack.ps1") @packArgs *>&1 | ForEach-Object { "$_" } |
            Tee-Object -FilePath (Join-Path $logs "$($j.Id)-match.log") -Append | Out-Host
        $ErrorActionPreference = "Stop"
        $tcTag = $config['tc'].Replace("+", "p").Replace(".", "")
        $summary = Join-Path $matchRoot "$($tag)_$tcTag\SUMMARY.txt"
        if (-not (Test-Path $summary)) {
            $row.Verdict = "stopped: match did not finish (see logs\$($j.Id)-match.log)"
            Save-Result $row; continue
        }
        $s = Get-Content $summary
        if ($s[1] -match 'Games: (\d+), .* score ([\d.]+)%') { $row.Games = $Matches[1]; $row.Score = "$($Matches[2])%" }
        if ($s[2] -match 'Elo:\s*(-?[\d.]+\s*\+/-\s*[\d.]+|-?[\d.]+)') { $row.Elo = $Matches[1] }
        $row.Verdict = if ($s[3] -match '^(\w+).*SPRT accepted (H[01])') { "$($Matches[1]) (SPRT $($Matches[2]))" } else { ($s[3] -split ':')[0] }
        if ($s.Count -gt 4) {
            $t = 0; $c = 0
            foreach ($m in [regex]::Matches($s[4], '(\d+) on time')) { $t += [int]$m.Groups[1].Value }
            foreach ($m in [regex]::Matches($s[4], '(\d+) crashed')) { $c += [int]$m.Groups[1].Value }
            if ($s[4] -match 'on time') { $row.Lost = "${t}t ${c}c" }
        }
        # Promote only on an SPRT pass, or with no SPRT on the 3.x rule at
        # 1,500 games or more. A cap reached without a decision changes nothing.
        $promote = $false
        if ($s[3] -match '^PASS: SPRT accepted H1') { $promote = $true }
        elseif ($s[3] -match '^PASS' -and -not $config['sprt'] -and [int]$row.Games -ge 1500) { $promote = $true }
        elseif ($s[3] -match '^(PASS|NEAR MISS|REJECT|UNDECIDED):' -and $s[3] -notmatch 'SPRT accepted' -and $config['sprt']) {
            $row.Verdict = "undecided at the cap"
        }
        # Soft pass (Sir, Dec 21): undecided at the game cap with LLR 1 or
        # more is promoted too, and logged as "kept (soft pass)".
        $softPass = $false; $softLlr = ""
        if (-not $promote -and $config['sprt'] -and $s[3] -match '^UNDECIDED:.*\(LLR (-?[\d.]+) of') {
            $softLlr = $Matches[1]
            if ([double]::Parse($softLlr, $inv) -ge 1.0) {
                $promote = $true; $softPass = $true
                $row.Verdict = "soft pass (LLR $softLlr at the cap)"
            }
        }
        if ($promote) {
            $best = $new
            $bestNote = if ($softPass) { "Soft pass $tag at $($config['tc']) on $(Get-Date -Format 'yyyy-MM-dd HH:mm'): LLR $softLlr at the cap, Elo $($row.Elo)" } else { "Passed $tag at $($config['tc']) on $(Get-Date -Format 'yyyy-MM-dd HH:mm')" }
            Set-Best $new $bestNote
            $row.Best = "yes"
            $histNote = if ($softPass) { "soft pass: undecided at the cap, LLR $softLlr, Elo $($row.Elo); promoted by the overnight queue" } else { "promoted by the overnight queue" }
            try { & (Join-Path $pack "elo_history.ps1") -Kept -SoftPass:$softPass -Id "$($tag)_$tcTag" -Note $histNote -Quiet }
            catch { Say "The Elo history was not updated: $($_.Exception.Message)" Yellow }
        }
        Save-Result $row
        } catch {
            $msg = ($_.Exception.Message -replace '\s+', ' ')
            Say "$($j.Id): error: $msg" Red
            $row.Verdict = "error: $msg"
            Save-Result $row
        }
    }
    Say "Queue finished. Results: $resultsTxt" Green
    try { & python (Join-Path $pack "training_totals.py") --quiet; Say "Training totals: $pack\history\TRAINING-TOTALS.txt" Gray }
    catch { Say "The training totals were not updated: $($_.Exception.Message)" Yellow }
    try { & (Join-Path $pack "elo_history.ps1") -Show } catch { Say "The Elo history could not be shown: $($_.Exception.Message)" Yellow }
} finally {
    [Coach.Power]::SetThreadExecutionState($ES_CONTINUOUS) | Out-Null
    Stop-Transcript | Out-Null
}
