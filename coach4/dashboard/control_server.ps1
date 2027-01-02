<#
Coach dashboard control helper: serves the dashboard at http://127.0.0.1:8765
and runs its two self-play buttons. Only this PC can reach it (it listens on
127.0.0.1 only), and a button press must carry the random key that this
helper put in the page, so no other web page can press them.

What it can do, and nothing else (plus updating the dashboard itself):
  Start  runs Codex's self-play (selfplay_run.ps1 -> run_datagen.ps1 in the
         datagen worktree) with a minutes or positions limit, new or resuming
         the latest run, in its own minimized "Coach self-play" window. It
         refuses while a match, a Coach engine, the tuner, the trainer or a
         build is running, unless the page asked to start anyway.
  Stop   writes STOP in the open run folder and sends Ctrl+C to the self-play
         window: the generator finishes the games in progress, then marks the
         run COMPLETE. Nothing is killed.
  Update fetches origin coach4/dashboard only, checks that commit out
         (detached) in the dashboard's own folder, and restarts the updater
         and this helper; the page then reloads itself. It refuses while a
         self-play Stop is still draining, if the folder is on another branch
         or has local changes, and shows git's message if git fails.
It never starts, stops or changes a match, tune, calibration or training run.

Run (normally from START_DASHBOARD.cmd):
  powershell -NoProfile -ExecutionPolicy Bypass -File control_server.ps1 -Repo G:\coach4
Options: -Port 8765  -DatagenRepo G:\coach4-datagen  -Data G:\nnue-data
         -Out <dashboard folder: data.js, selfplay-state.json, selfplay-logs>
         -StopOthers (stop another copy of this helper first)
#>
param(
    [string]$Repo = "",
    [string]$DatagenRepo = "G:\coach4-datagen",
    [string]$Data = "G:\nnue-data",
    [int]$Port = 8765,
    [string]$Out = "",
    [switch]$StopOthers,
    [string]$Branch = "coach4/dashboard"
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
. ([IO.Path]::Combine($here, "selfplay_common.ps1"))
if ($Out -and (Test-ProtectedData $Out)) { throw "Dashboard output must be outside the data tree" }
if (-not $Repo) { $Repo = [IO.Path]::GetFullPath([IO.Path]::Combine($here, "..", "..")) }
if (-not $Out) { $Out = $here }
$stateFile = SpJoin $Out "selfplay-state.json"
$logDir = SpJoin $Out "selfplay-logs"
$bestNet = SpJoin $Repo "coach4" "pack" "BEST_NET.txt"
$onWindows = ([Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT)
$token = [guid]::NewGuid().ToString("N")
$allowedHosts = @("127.0.0.1:$Port", "localhost:$Port")
$allowedOrigins = @("http://127.0.0.1:$Port", "http://localhost:$Port")
$inv = [Globalization.CultureInfo]::InvariantCulture
$dashRepo = [IO.Path]::GetFullPath([IO.Path]::Combine($here, "..", ".."))
$startedAt = (Get-Date).ToString("yyyy-MM-ddTHH:mm:ss", $inv)

if ($StopOthers) {
    foreach ($id in (Get-ScriptProcessIds "control_server.ps1")) {
        try { Stop-Process -Id $id -Force -ErrorAction Stop; Write-Host "Stopped an older control helper." -ForegroundColor Yellow } catch { }
    }
    Start-Sleep -Milliseconds 500
}

$mutex = New-Object Threading.Mutex($false, "CoachDashboardControl")
$haveLock = $false
try { $haveLock = $mutex.WaitOne(0) } catch [Threading.AbandonedMutexException] { $haveLock = $true }
if (-not $haveLock) { Write-Host "A Coach dashboard control helper is already running; this one stops." -ForegroundColor Yellow; return }

function Send-Response($stream, [int]$code, [string]$type, [string]$body) {
    $reason = @{ 200 = "OK"; 400 = "Bad Request"; 403 = "Forbidden"; 404 = "Not Found"; 405 = "Method Not Allowed"; 409 = "Conflict"; 500 = "Internal Server Error"; 501 = "Not Implemented" }[$code]
    $bytes = [Text.Encoding]::UTF8.GetBytes($body)
    $head = "HTTP/1.1 $code $reason`r`nContent-Type: $type`r`nContent-Length: $($bytes.Length)`r`nCache-Control: no-store`r`nX-Content-Type-Options: nosniff`r`nConnection: close`r`n`r`n"
    $hb = [Text.Encoding]::ASCII.GetBytes($head)
    $stream.Write($hb, 0, $hb.Length)
    $stream.Write($bytes, 0, $bytes.Length)
}

function Send-Json($stream, [int]$code, $obj) { Send-Response $stream $code "application/json; charset=utf-8" (ConvertTo-Json -InputObject $obj -Depth 6 -Compress) }

function Read-Request($stream) {
    $buf = New-Object byte[] 1
    $headBytes = New-Object Collections.Generic.List[byte]
    while ($headBytes.Count -lt 65536) {
        $n = $stream.Read($buf, 0, 1)
        if ($n -le 0) { break }
        $headBytes.Add($buf[0])
        $c = $headBytes.Count
        if ($c -ge 4 -and $headBytes[$c - 4] -eq 13 -and $headBytes[$c - 3] -eq 10 -and $headBytes[$c - 2] -eq 13 -and $headBytes[$c - 1] -eq 10) { break }
    }
    $text = [Text.Encoding]::ASCII.GetString($headBytes.ToArray())
    $lines = $text -split "`r`n"
    if (-not $lines[0]) { return $null }
    $parts = $lines[0] -split ' '
    $headers = @{}
    foreach ($l in $lines | Select-Object -Skip 1) {
        $i = $l.IndexOf(':')
        if ($i -gt 0) { $headers[$l.Substring(0, $i).Trim().ToLower()] = $l.Substring($i + 1).Trim() }
    }
    $body = ""
    $len = 0
    if ($headers.ContainsKey("content-length")) { [int]::TryParse($headers["content-length"], [ref]$len) | Out-Null }
    if ($len -gt 0 -and $len -le 8192) {
        $bodyBytes = New-Object byte[] $len
        $read = 0
        while ($read -lt $len) { $n = $stream.Read($bodyBytes, $read, $len - $read); if ($n -le 0) { break }; $read += $n }
        $body = [Text.Encoding]::UTF8.GetString($bodyBytes, 0, $read)
    }
    $path = $parts[1]
    $q = $path.IndexOf('?')
    if ($q -ge 0) { $path = $path.Substring(0, $q) }
    return @{ Method = $parts[0]; Path = $path; Headers = $headers; Body = $body }
}

function Get-RunnerPid {
    $st = SpReadJson $stateFile
    if (-not $st -or -not $st.runnerPid) { return 0 }
    $p = Get-Process -Id ([int]$st.runnerPid) -ErrorAction SilentlyContinue
    if ($p -and $p.ProcessName -match '^(powershell|pwsh)$' -and $st.runnerStart -eq $p.StartTime.ToUniversalTime().Ticks.ToString()) { return [int]$st.runnerPid }
    return 0
}

function Save-State($obj) {
    $json = ConvertTo-Json -InputObject $obj -Depth 4
    [IO.File]::WriteAllText($stateFile + ".tmp", $json, (New-Object Text.UTF8Encoding $false))
    Move-Item -LiteralPath ($stateFile + ".tmp") -Destination $stateFile -Force
}

function Start-SelfPlay($req) {
    if (-not $onWindows) { return @(501, @{ ok = $false; message = "Self-play can only be started on Windows." }) }
    $opt = $null
    try { $opt = $req.Body | ConvertFrom-Json } catch { return @(400, @{ ok = $false; message = "The request was not readable." }) }
    $minutes = 0.0; $positions = [long]0
    if ($opt.minutes) { $minutes = [double]$opt.minutes }
    if ($opt.positions) { $positions = [long]$opt.positions }
    if ($minutes -lt 0 -or $minutes -gt 1440 -or $positions -lt 0 -or $positions -gt 100000000) { return @(400, @{ ok = $false; message = "Use 1 to 1,440 minutes and up to 100,000,000 positions." }) }
    if ($minutes -le 0 -and $positions -le 0) { return @(400, @{ ok = $false; message = "Give a time limit or a position limit." }) }
    $resume = ($opt.mode -eq "resume")
    $busy = Get-BusyPrograms
    if ($busy.selfplayProcesses -gt 0 -or (Get-RunnerPid)) { return @(409, @{ ok = $false; message = "Self-play is already running." }) }
    if ($busy.programs.Count -and -not $opt.force) {
        return @(409, @{ ok = $false; busy = $busy.programs; message = "The CPU is in use: " + (($busy.programs | ForEach-Object { $_.what }) -join ", ") + ". Self-play would slow it down and make its results unreliable." })
    }
    $launcher = SpJoin $DatagenRepo "coach4" "pack" "run_datagen.ps1"
    if (-not (Test-Path -LiteralPath $launcher)) { return @(500, @{ ok = $false; message = "Codex's launcher is missing: $launcher. Set up the G:\coach4-datagen worktree first." }) }
    if (-not (Test-Path -LiteralPath $bestNet)) { return @(500, @{ ok = $false; message = "BEST_NET.txt is missing: $bestNet" }) }
    # A STOP left in the run to resume would end it at once.
    $root = SpJoin $Data "selfplay"
    if ($resume -and (Test-Path -LiteralPath $root)) {
        if (Get-ChildItem -LiteralPath $root -Directory -Filter "run-loop-*" | Where-Object { Test-Path -LiteralPath (SpJoin $_.FullName "INCOMPLETE") }) {
            return @(409, @{ ok = $false; message = "Resume loop runs only from the loop launcher." })
        }
        Get-ChildItem -LiteralPath $root -Directory -Filter "run-*" -ErrorAction SilentlyContinue | Where-Object Name -NotLike 'run-loop-*' | ForEach-Object {
            $s = SpJoin $_.FullName "STOP"; if (Test-Path -LiteralPath $s) { Remove-Item -LiteralPath $s -Force }
        }
    }
    $argList = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ('"' + (SpJoin $here "selfplay_run.ps1") + '"'),
        "-DatagenRepo", ('"' + $DatagenRepo + '"'), "-BestNet", ('"' + $bestNet + '"'), "-Data", ('"' + $Data + '"'),
        "-LogDir", ('"' + $logDir + '"'))
    if ($minutes -gt 0) { $argList += @("-Minutes", $minutes.ToString($inv)) }
    if ($positions -gt 0) { $argList += @("-MaxPositions", "$positions") }
    if ($resume) { $argList += "-ResumeLatest" }
    $proc = Start-Process -FilePath "powershell.exe" -ArgumentList $argList -WindowStyle Minimized -PassThru
    Save-State ([ordered]@{
        started = (Get-Date).ToString("yyyy-MM-ddTHH:mm:ss", $inv); mode = $(if ($resume) { "resume latest" } else { "new run" })
        minutes = $minutes; positions = $positions; runnerPid = $proc.Id; runnerStart = $proc.StartTime.ToUniversalTime().Ticks.ToString(); forced = [bool]$opt.force
        busyAtStart = @($busy.programs | ForEach-Object { $_.what }); stopRequested = ""
    })
    $limit = @()
    if ($minutes -gt 0) { $limit += "$minutes minutes" }
    if ($positions -gt 0) { $limit += ("{0:N0} positions" -f $positions) }
    Write-Host ("{0}  Start: {1}, {2}{3}" -f (Get-Date -Format "HH:mm:ss"), $(if ($resume) { "resume latest" } else { "new run" }), ($limit -join " or "), $(if ($opt.force) { " (started anyway)" } else { "" })) -ForegroundColor Cyan
    return @(200, @{ ok = $true; message = "Self-play is starting (" + ($limit -join " or ") + "). It builds the generator first, which takes a minute; then progress shows here." })
}

function Stop-SelfPlay {
    if (-not $onWindows) { return @(501, @{ ok = $false; message = "Self-play can only be stopped on Windows." }) }
    $gen = @(Get-Process -Name "coach4-datagen" -ErrorAction SilentlyContinue)
    $runner = Get-RunnerPid
    if (-not $runner) { return @(409, @{ ok = $false; message = "No dashboard-owned self-play is running." }) }
    # STOP in the open run: Codex's generator drains on it (once it reads it).
    $root = SpJoin $Data "selfplay"
    if (Test-Path -LiteralPath $root) {
        $open = Get-ChildItem -LiteralPath $root -Directory -Filter "run-*" -ErrorAction SilentlyContinue | Sort-Object Name -Descending |
            Where-Object { $_.Name -notlike "run-loop-*" -and (Test-Path -LiteralPath (SpJoin $_.FullName "INCOMPLETE")) } | Select-Object -First 1
        if ($open) { Set-Content -LiteralPath (SpJoin $open.FullName "STOP") -Value ("Stop requested from the dashboard at " + (Get-Date -Format "yyyy-MM-dd HH:mm:ss")) }
    }
    # And Ctrl+C in the self-play window, as if pressed there.
    $target = $runner
    $helper = Start-Process -FilePath "powershell.exe" -ArgumentList @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ('"' + (SpJoin $here "send_ctrl_c.ps1") + '"'), "-TargetPid", "$target") -WindowStyle Hidden -Wait -PassThru
    $st = SpReadJson $stateFile
    if ($st) { $st.stopRequested = (Get-Date).ToString("yyyy-MM-ddTHH:mm:ss", $inv); Save-State $st }
    Write-Host ("{0}  Stop: Ctrl+C sent to process {1} (helper exit {2})" -f (Get-Date -Format "HH:mm:ss"), $target, $helper.ExitCode) -ForegroundColor Cyan
    if ($helper.ExitCode -ne 0) { return @(500, @{ ok = $false; message = "Could not send Ctrl+C to the self-play window (code $($helper.ExitCode)). Press Ctrl+C in the window titled Coach self-play." }) }
    return @(200, @{ ok = $true; message = "Stop sent. The games in progress finish first, then the run is marked complete." })
}

function Update-Dashboard {
    # 1. Never while a self-play Stop is still draining.
    $st = SpReadJson $stateFile
    $draining = $st -and $st.stopRequested -and @(Get-Process -Name "coach4-datagen" -ErrorAction SilentlyContinue).Count
    if ($draining) { return @(409, @{ ok = $false; message = "Self-play is still finishing its games after Stop. Update once it has stopped." }) }
    try {
        # 2. Only the dashboard's own folder, on its own branch or detached.
        $top = [IO.Path]::GetFullPath((Invoke-SpGit $dashRepo @("rev-parse", "--show-toplevel")).Trim())
        if ($top.TrimEnd('\', '/') -ne $dashRepo.TrimEnd('\', '/')) { return @(409, @{ ok = $false; message = "The dashboard is not in its own git folder ($top), so it cannot update itself." }) }
        $ref = ""
        try { $ref = (Invoke-SpGit $dashRepo @("symbolic-ref", "-q", "--short", "HEAD")).Trim() } catch { $ref = "" }
        if ($ref -and $ref -ne $Branch) { return @(409, @{ ok = $false; message = "This dashboard runs from a folder on branch $ref, not its own folder, so the Update button does nothing here. Use the dashboard in G:\coach4-dashboard." }) }
        $dirty = (Invoke-SpGit $dashRepo @("status", "--porcelain", "--untracked-files=no")).Trim()
        if ($dirty) { return @(409, @{ ok = $false; message = "The dashboard folder has local changes, so it was not updated: " + (($dirty -split "\r?\n") -join "; ") }) }
        # 3. Fetch the dashboard branch only, and check out that commit.
        $before = (Invoke-SpGit $dashRepo @("rev-parse", "--short", "HEAD")).Trim()
        Invoke-SpGit $dashRepo @("fetch", "--quiet", "origin", $Branch) 90000 | Out-Null
        $target = (Invoke-SpGit $dashRepo @("rev-parse", "--short", "FETCH_HEAD")).Trim()
        if ($target -eq $before) { return @(200, @{ ok = $true; message = "The dashboard is already up to date ($before)."; commit = $before; restarting = $false }) }
        Invoke-SpGit $dashRepo @("checkout", "--quiet", "--detach", "FETCH_HEAD") 60000 | Out-Null
    } catch { return @(500, @{ ok = $false; message = "The update stopped: " + $_.Exception.Message }) }
    # 4. Restart the updater and this helper with the new files.
    $shellExe = (Get-Process -Id $PID).Path
    $restart = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ('"' + (SpJoin $here "restart_dashboard.ps1") + '"'),
        "-Repo", ('"' + $Repo + '"'), "-Data", ('"' + $Data + '"'), "-DatagenRepo", ('"' + $DatagenRepo + '"'),
        "-Port", "$Port", "-Out", ('"' + $Out + '"'), "-Branch", $Branch)
    if ($onWindows) { Start-Process -FilePath $shellExe -ArgumentList $restart -WindowStyle Hidden | Out-Null } else { Start-Process -FilePath $shellExe -ArgumentList $restart | Out-Null }
    Write-Host ("{0}  Update: {1} -> {2}; restarting the updater and this helper." -f (Get-Date -Format "HH:mm:ss"), $before, $target) -ForegroundColor Cyan
    return @(200, @{ ok = $true; message = "Updated from $before to $target. Restarting; the page reloads by itself."; commit = $target; restarting = $true })
}

function Handle($client) {
    $stream = $client.GetStream()
    $stream.ReadTimeout = 5000
    $req = Read-Request $stream
    if (-not $req) { return }
    $hostHeader = $req.Headers["host"]
    if ($allowedHosts -notcontains $hostHeader) { Send-Response $stream 403 "text/plain" "Open the dashboard at http://127.0.0.1:$Port/"; return }
    if ($req.Method -eq "GET") {
        switch ($req.Path) {
            { $_ -eq "/" -or $_ -eq "/dashboard.html" } {
                $html = SpReadText (SpJoin $here "dashboard.html")
                $html = $html.Replace('<meta name="coach-control" content="">', '<meta name="coach-control" content="' + $token + '">')
                Send-Response $stream 200 "text/html; charset=utf-8" $html; return
            }
            "/data.js" {
                $f = SpJoin $Out "data.js"
                if (Test-Path -LiteralPath $f) { Send-Response $stream 200 "application/javascript; charset=utf-8" (SpReadText $f) }
                else { Send-Response $stream 404 "text/plain" "No data.js yet" }
                return
            }
            "/control/status" { Send-Json $stream 200 (Get-SelfPlay $Data $stateFile $logDir); return }
            "/control/version" {
                $c = ""; try { $c = (Invoke-SpGit $dashRepo @("rev-parse", "--short", "HEAD")).Trim() } catch { }
                Send-Json $stream 200 @{ commit = $c; pid = $PID; started = $startedAt }; return
            }
            default { Send-Response $stream 404 "text/plain" "Not found"; return }
        }
    }
    if ($req.Method -ne "POST") { Send-Response $stream 405 "text/plain" "Not allowed"; return }
    $origin = $req.Headers["origin"]
    if (($origin -and $allowedOrigins -notcontains $origin) -or $req.Headers["x-coach-token"] -ne $token -or $req.Headers["content-type"] -notlike "application/json*") {
        Send-Json $stream 403 @{ ok = $false; message = "Refused: this button press did not come from the dashboard page. Reload the page and try again." }; return
    }
    if ($req.Path -in @("/control/start","/control/stop") -and (Test-ProtectedData $Data)) {
        Send-Json $stream 403 @{ ok = $false; message = "This data folder is read-only on the dashboard." }
        return
    }
    $r = $null
    switch ($req.Path) {
        "/control/start" { $r = Start-SelfPlay $req }
        "/control/stop" { $r = Stop-SelfPlay }
        "/control/update" { $r = Update-Dashboard }
        default { $r = @(404, @{ ok = $false; message = "Unknown button" }) }
    }
    Send-Json $stream $r[0] $r[1]
}

$listener = New-Object Net.Sockets.TcpListener([Net.IPAddress]::Loopback, $Port)
# After an update the old helper may need a moment to let go of the port.
$listening = $false
for ($try = 0; $try -lt 20 -and -not $listening; $try++) {
    try { $listener.Start(); $listening = $true } catch { Start-Sleep -Milliseconds 500 }
}
if (-not $listening) { Write-Host "Port $Port on 127.0.0.1 is in use, so the dashboard helper cannot start." -ForegroundColor Red; return }
try { $Host.UI.RawUI.WindowTitle = "Coach dashboard control" } catch { }
Write-Host "Coach dashboard control: http://127.0.0.1:$Port/ (this PC only). Self-play from $DatagenRepo, data in $Data. Close this window to turn the buttons off." -ForegroundColor Cyan
try {
    while ($true) {
        $client = $listener.AcceptTcpClient()
        try { Handle $client }
        catch { try { Send-Json $client.GetStream() 500 @{ ok = $false; message = $_.Exception.Message } } catch { }; Write-Host ("{0}  error: {1}" -f (Get-Date -Format "HH:mm:ss"), $_.Exception.Message) -ForegroundColor Yellow }
        finally { $client.Close() }
    }
} finally { $listener.Stop() }
