<#
CI test of the dashboard's self-play buttons on Windows, with a stand-in
generator (fake_datagen.cs) and a stand-in busy program (fastchess.exe):
1. the page carries a key; a press without it, or from another site, is refused;
2. Start is refused while "fastchess" runs, naming it;
3. Start runs the generator through selfplay_run.ps1 and run_datagen.ps1;
4. Stop sends Ctrl+C: the generator drains and the run ends COMPLETE.
Run with PowerShell 7 (Invoke-WebRequest -SkipHttpErrorCheck):
  pwsh -File control_test.ps1 -Sim <sample Coach folder> -Work <empty folder> -Shell powershell
#>
param(
    [Parameter(Mandatory = $true)][string]$Sim,
    [Parameter(Mandatory = $true)][string]$Work,
    [string]$Shell = "powershell",
    [int]$Port = 8765
)
$ErrorActionPreference = "Stop"
$dash = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$fake = Join-Path $Work "fake-datagen"
$data = Join-Path $Work "spdata"
$out = Join-Path $Work "out-ctl"
New-Item -ItemType Directory -Force -Path $Work, $data, $out | Out-Null
Copy-Item -Recurse -Force (Join-Path $dash "test\fake_datagen") $fake
$exeDir = Join-Path $fake "coach3\target\release"
New-Item -ItemType Directory -Force -Path $exeDir | Out-Null

function Build-Exe([string]$source, [string]$exe) {
    # Windows PowerShell 5.1's Add-Type can write a console program.
    $cmd = "Add-Type -TypeDefinition ([IO.File]::ReadAllText('$source')) -OutputAssembly '$exe' -OutputType ConsoleApplication"
    & powershell.exe -NoProfile -Command $cmd
    if (-not (Test-Path -LiteralPath $exe)) { throw "Could not build $exe" }
}
Build-Exe (Join-Path $dash "test\fake_datagen.cs") (Join-Path $exeDir "coach4-datagen.exe")
$busyDir = Join-Path $Work "busy"
New-Item -ItemType Directory -Force -Path $busyDir | Out-Null
Build-Exe (Join-Path $dash "test\fake_sleeper.cs") (Join-Path $busyDir "fastchess.exe")

$base = "http://127.0.0.1:$Port"
$server = Start-Process -FilePath $Shell -ArgumentList @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ('"' + (Join-Path $dash "control_server.ps1") + '"'),
    "-Repo", ('"' + $Sim + '"'), "-Data", ('"' + $data + '"'), "-DatagenRepo", ('"' + $fake + '"'), "-Port", "$Port", "-Out", ('"' + $out + '"')) -PassThru -WindowStyle Hidden
function Check([bool]$ok, [string]$what) { if (-not $ok) { throw "FAIL: $what" }; Write-Host "ok: $what" }
function Wait-Until([scriptblock]$cond, [int]$seconds, [string]$what) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    while ($t.Elapsed.TotalSeconds -lt $seconds) { if (& $cond) { Write-Host "ok: $what ($([int]$t.Elapsed.TotalSeconds) s)"; return }; Start-Sleep -Milliseconds 500 }
    throw "FAIL: $what (waited $seconds s)"
}
function Post([string]$path, $body, [hashtable]$headers) {
    $r = Invoke-WebRequest -Uri ($base + $path) -Method Post -Body (ConvertTo-Json $body) -ContentType "application/json" -Headers $headers -SkipHttpErrorCheck -UseBasicParsing
    return [pscustomobject]@{ Code = [int]$r.StatusCode; Body = ($r.Content | ConvertFrom-Json) }
}
$busy = $null
try {
    Wait-Until { try { (Invoke-WebRequest -Uri "$base/control/status" -UseBasicParsing -SkipHttpErrorCheck).StatusCode -eq 200 } catch { $false } } 30 "the control helper answers"
    $page = (Invoke-WebRequest -Uri "$base/" -UseBasicParsing).Content
    Check ($page -match 'name="coach-control" content="([0-9a-f]{32})"') "the page carries a key"
    $token = $Matches[1]
    $good = @{ "X-Coach-Token" = $token }

    $r = Post "/control/start" @{ minutes = 5 } @{}
    Check ($r.Code -eq 403) "a press without the key is refused"
    $r = Post "/control/start" @{ minutes = 5 } @{ "X-Coach-Token" = $token; "Origin" = "http://evil.example" }
    Check ($r.Code -eq 403) "a press from another site is refused"
    $r = Post "/control/start" @{ } $good
    Check ($r.Code -eq 400) "a start with no limit is refused"
    $r = Post "/control/stop" @{ } $good
    Check ($r.Code -eq 409) "Stop with nothing running says so"

    $busy = Start-Process -FilePath (Join-Path $busyDir "fastchess.exe") -PassThru -WindowStyle Hidden
    Start-Sleep -Seconds 1
    $r = Post "/control/start" @{ minutes = 30; mode = "new" } $good
    Check ($r.Code -eq 409 -and $r.Body.message -match "fastchess") "Start is refused while a match runs, naming fastchess"
    $st = Invoke-RestMethod -Uri "$base/control/status"
    Check (@($st.busy | Where-Object { $_.what -match "fastchess" }).Count -eq 1) "the status lists the busy match"
    Stop-Process -Id $busy.Id -Force; $busy = $null
    Start-Sleep -Seconds 1

    $r = Post "/control/start" @{ minutes = 30; mode = "new" } $good
    Check ($r.Code -eq 200 -and $r.Body.ok) "Start runs self-play"
    Wait-Until { @(Get-Process -Name "coach4-datagen" -ErrorAction SilentlyContinue).Count -eq 1 } 60 "the generator is running"
    Wait-Until { $s = Invoke-RestMethod -Uri "$base/control/status"; $s.running -and $s.run -and $s.run.positions -gt 0 } 30 "the status shows positions growing"
    $r = Post "/control/start" @{ minutes = 30; mode = "new" } $good
    Check ($r.Code -eq 409) "a second Start is refused while self-play runs"

    $r = Post "/control/stop" @{ } $good
    Check ($r.Code -eq 200 -and $r.Body.ok) "Stop sends Ctrl+C"
    $run = Get-ChildItem -LiteralPath (Join-Path $data "selfplay") -Directory | Select-Object -First 1
    Wait-Until { (Test-Path (Join-Path $run.FullName "COMPLETE")) -and -not (Test-Path (Join-Path $run.FullName "INCOMPLETE")) } 60 "the run drained and is marked COMPLETE"
    Wait-Until { @(Get-Process -Name "coach4-datagen" -ErrorAction SilentlyContinue).Count -eq 0 } 30 "the generator exited by itself"
    Check (Test-Path (Join-Path $run.FullName "STOP")) "Stop also left a STOP file for the generator"
    $s = Invoke-RestMethod -Uri "$base/control/status"
    Check ((-not $s.running) -and $s.run.status -eq "complete") "the status shows the run complete"
    Wait-Until { $log = Get-ChildItem -LiteralPath (Join-Path $out "selfplay-logs") -Filter "selfplay-*.log" | Select-Object -First 1; $log -and ((Get-Content -Raw $log.FullName) -match "Self-play (finished|started)") } 20 "the self-play log was written"
    # Update is refused while a self-play Stop is still draining.
    $drainDir = Join-Path $Work "drain"
    New-Item -ItemType Directory -Force -Path $drainDir | Out-Null
    $env:FAKE_DATAGEN_OUT = $drainDir
    $gen = Start-Process -FilePath (Join-Path $exeDir "coach4-datagen.exe") -PassThru -WindowStyle Hidden
    Remove-Item Env:FAKE_DATAGEN_OUT
    try {
        Start-Sleep -Seconds 1
        $r = Post "/control/stop" @{ } $good
        Check ($r.Code -eq 409) "Cannot stop a generator outside the dashboard"
        $r = Post "/control/update" @{ } $good
        Check ($r.Code -eq 409 -and $r.Body.message -match "finishing its games") "Update is refused while a self-play Stop is draining"
    } finally { Stop-Process -Id $gen.Id -Force -ErrorAction SilentlyContinue }
    Write-Host "All control checks passed."
} finally {
    if ($busy) { Stop-Process -Id $busy.Id -Force -ErrorAction SilentlyContinue }
    Get-Process -Name "coach4-datagen" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
}
