<#
Shared by update_dashboard.ps1 (read only) and control_server.ps1: what is
keeping the CPU busy, and where Codex's self-play generator stands.

Self-play runs live in <Data>\selfplay\run-<time>\ (Codex's run_datagen.ps1):
INCOMPLETE while a run is open, COMPLETE once it drained cleanly,
checkpoint.json (counts, generation_seconds) after every game, metadata.json,
stats.json at the end. The dashboard's own selfplay-state.json (written by
control_server.ps1 on Start) adds the limit and start time for "time left".
#>

function SpJoin {
    $p = $args[0]
    for ($i = 1; $i -lt $args.Count; $i++) { $p = [IO.Path]::Combine($p, $args[$i]) }
    return $p
}

function SpReadText([string]$file) {
    $fs = New-Object IO.FileStream($file, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
    try { $sr = New-Object IO.StreamReader($fs, [Text.Encoding]::UTF8, $true); return $sr.ReadToEnd() } finally { $fs.Dispose() }
}

function SpReadJson([string]$file) {
    if (-not (Test-Path -LiteralPath $file)) { return $null }
    try { return (SpReadText $file) | ConvertFrom-Json } catch { return $null }
}

# Programs that use the CPU hard: a match, a Coach engine, the tuner, the
# trainer, a build. Self-play's own generator is listed apart.
function Get-BusyPrograms {
    $busy = @{}
    $selfplay = 0
    foreach ($p in Get-Process -ErrorAction SilentlyContinue) {
        $n = $p.ProcessName.ToLower()
        if ($n -eq "coach4-datagen") { $selfplay++; continue }
        $label = $null
        if ($n -eq "fastchess") { $label = "fastchess (a match)" }
        elseif ($n -eq "coach4-spsa") { $label = "the search tuner" }
        elseif ($n -eq "coach4-trainer" -or $n -like "bullet*") { $label = "net training" }
        elseif ($n -eq "cargo" -or $n -eq "rustc") { $label = "a Rust build" }
        elseif ($n -like "coach*") { $label = "a Coach engine ($n)" }
        if ($label) { if (-not $busy.ContainsKey($label)) { $busy[$label] = 0 }; $busy[$label]++ }
    }
    $list = @()
    foreach ($k in ($busy.Keys | Sort-Object)) { $list += [pscustomobject]@{ what = $k; count = $busy[$k] } }
    return [pscustomobject]@{ programs = $list; selfplayProcesses = $selfplay }
}

function Get-CpuLoad {
    try {
        $v = @(Get-CimInstance Win32_Processor -ErrorAction Stop | ForEach-Object { $_.LoadPercentage } | Where-Object { $_ -ne $null })
        if ($v.Count) { return [int][math]::Round(($v | Measure-Object -Average).Average) }
    } catch { }
    return $null
}

function Get-SelfPlay([string]$Data, [string]$StateFile, [string]$LogDir) {
    $root = SpJoin $Data "selfplay"
    $busy = Get-BusyPrograms
    $result = [ordered]@{
        data = $Data; running = ($busy.selfplayProcesses -gt 0); run = $null; runs = 0
        state = $null; logTail = @(); busy = $busy.programs; cpu = (Get-CpuLoad)
    }
    $st = SpReadJson $StateFile
    if ($st) { $result.state = $st }
    if (Test-Path -LiteralPath $root) {
        $dirs = @(Get-ChildItem -LiteralPath $root -Directory -Filter "run-*" -ErrorAction SilentlyContinue | Sort-Object Name -Descending)
        $result.runs = $dirs.Count
        if ($dirs.Count) {
            # The open run (INCOMPLETE) if there is one, otherwise the newest.
            $pick = $dirs | Where-Object { Test-Path -LiteralPath (SpJoin $_.FullName "INCOMPLETE") } | Select-Object -First 1
            if (-not $pick) { $pick = $dirs[0] }
            $cp = SpReadJson (SpJoin $pick.FullName "checkpoint.json")
            $meta = SpReadJson (SpJoin $pick.FullName "metadata.json")
            $complete = Test-Path -LiteralPath (SpJoin $pick.FullName "COMPLETE")
            $incomplete = Test-Path -LiteralPath (SpJoin $pick.FullName "INCOMPLETE")
            $positions = 0; $games = 0; $deduped = 0; $weighted = 0; $seconds = 0.0
            if ($cp -and $cp.counts) {
                $positions = [long]$cp.counts.positions; $games = [long]$cp.counts.games
                $deduped = [long]$cp.counts.dedupe_skipped; $weighted = [long]$cp.counts.weighted_rows
            }
            if ($cp -and $cp.generation_seconds) { $seconds = [double]$cp.generation_seconds }
            $cpItem = Get-Item -LiteralPath (SpJoin $pick.FullName "checkpoint.json") -ErrorAction SilentlyContinue
            $stopFile = Test-Path -LiteralPath (SpJoin $pick.FullName "STOP")
            $status = if ($result.running -and $incomplete) { "running" } elseif ($complete -and -not $incomplete) { "complete" } elseif ($incomplete) { "stopped before it finished" } else { "unknown" }
            $result.run = [pscustomobject]@{
                name = $pick.Name; folder = $pick.FullName; status = $status
                positions = $positions; games = $games; deduped = $deduped; weightedRows = $weighted
                seconds = $seconds; perHour = $(if ($seconds -gt 60) { [long](3600.0 * $positions / $seconds) } else { 0 })
                updated = $(if ($cpItem) { $cpItem.LastWriteTime.ToString("yyyy-MM-ddTHH:mm:ss", [Globalization.CultureInfo]::InvariantCulture) } else { "" })
                stopRequested = $stopFile
                stockfish = $(if ($meta -and $meta.stockfish_name) { [string]$meta.stockfish_name } else { "" })
                netSha = $(if ($meta -and $meta.net_sha256) { ([string]$meta.net_sha256).Substring(0, [math]::Min(12, ([string]$meta.net_sha256).Length)) } else { "" })
            }
        }
    }
    if ($LogDir -and (Test-Path -LiteralPath $LogDir)) {
        $log = Get-ChildItem -LiteralPath $LogDir -Filter "selfplay-*.log" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($log) {
            $lines = @((SpReadText $log.FullName) -split "\r?\n" | Where-Object { $_.Trim() -and $_ -notmatch '^\*{10,}' })
            if ($lines.Count -gt 12) { $lines = $lines[($lines.Count - 12)..($lines.Count - 1)] }
            $result.logTail = $lines
            $result.logName = $log.Name
        }
    }
    return [pscustomobject]$result
}
