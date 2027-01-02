<#
Shared by update_dashboard.ps1 (read only) and control_server.ps1: what is
keeping the CPU busy, and where Codex's self-play generator stands.

Self-play runs live in <Data>\selfplay\run-<time>\ (Codex's run_datagen.ps1):
INCOMPLETE while a run is open, COMPLETE once it drained cleanly,
checkpoint.json (counts, generation_seconds) after every game, metadata.json,
stats.json at the end. The dashboard's own selfplay-state.json (written by
control_server.ps1 on Start) adds the limit and start time for "time left".
#>

function Test-ProtectedData([string]$Path) {
    return [IO.Path]::GetFullPath($Path) -match '^G:[\\/]nnue-data([\\/]|$)'
}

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

# PowerShell processes (other than this one) that run the given dashboard
# script, by its name on their command line. Windows: CIM; elsewhere,
# PowerShell 7's Process.CommandLine.
function Get-ScriptProcessIds([string]$ScriptName) {
    $ids = @()
    try {
        $ids = @(Get-CimInstance Win32_Process -ErrorAction Stop | Where-Object {
            $_.ProcessId -ne $PID -and $_.Name -match '^(powershell|pwsh)(\.exe)?$' -and $_.CommandLine -like "*$ScriptName*"
        } | ForEach-Object { [int]$_.ProcessId })
    } catch {
        try {
            $ids = @(Get-Process -ErrorAction SilentlyContinue | Where-Object {
                $_.Id -ne $PID -and $_.ProcessName -match '^(powershell|pwsh)$' -and $_.CommandLine -like "*$ScriptName*"
            } | ForEach-Object { [int]$_.Id })
        } catch { }
    }
    return ,$ids
}

# git with a time limit and no password prompt; throws with git's own message.
function Invoke-SpGit([string]$dir, [string[]]$gitArgs, [int]$timeoutMs = 20000) {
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
    if ($proc.ExitCode -ne 0) { throw ("git " + ($gitArgs -join " ") + ": " + ($stderr.Result.Trim() -replace '\s+', ' ')) }
    return $stdout.Result
}

# The dashboard's own version and whether origin has a newer one (after a
# fetch of the dashboard branch, which changes no files).
function Get-DashboardVersion([string]$DashRepo, [string]$Branch) {
    $v = [ordered]@{ current = ""; latest = ""; behind = 0; changes = @(); branch = $Branch; head = "" }
    try {
        $v.current = (Invoke-SpGit $DashRepo @("rev-parse", "--short", "HEAD")).Trim()
        $ref = ""
        try { $ref = (Invoke-SpGit $DashRepo @("symbolic-ref", "-q", "--short", "HEAD")).Trim() } catch { $ref = "" }
        $v.head = $(if ($ref) { $ref } else { "detached" })
        $latest = ""
        try { $latest = (Invoke-SpGit $DashRepo @("rev-parse", "--short", "origin/$Branch")).Trim() } catch { }
        $v.latest = $latest
        if ($latest -and $latest -ne $v.current) {
            $v.behind = [int](Invoke-SpGit $DashRepo @("rev-list", "--count", "HEAD..origin/$Branch")).Trim()
            $log = Invoke-SpGit $DashRepo @("log", "-n", "10", "--format=%h%x09%s", "HEAD..origin/$Branch")
            $v.changes = @(($log -split "\r?\n") | Where-Object { $_ } | ForEach-Object {
                $p = $_ -split "`t", 2; [pscustomobject]@{ sha = $p[0]; subject = $(if ($p.Count -gt 1) { $p[1] } else { "" }) } })
        }
    } catch { }
    return [pscustomobject]$v
}
