<#
CI test of the dashboard's Update button, on Windows and Linux:
a dashboard folder (detached, like G:\coach4-dashboard) whose origin gets a
newer commit; the updater reports it; Update is refused with local changes or
on another branch; then Update checks the new commit out, restarts the
helper and the updater, and the helper comes back on the new commit.
Run with PowerShell 7:
  pwsh -File update_test.ps1 -Sim <sample Coach folder> -Work <empty folder> -Shell pwsh
#>
param(
    [Parameter(Mandatory = $true)][string]$Sim,
    [Parameter(Mandatory = $true)][string]$Work,
    [string]$Shell = "pwsh",
    [int]$Port = 8768
)
$ErrorActionPreference = "Stop"
$dash = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
. (Join-Path $dash "selfplay_common.ps1")
function Check([bool]$ok, [string]$what) { if (-not $ok) { throw "FAIL: $what" }; Write-Host "ok: $what" }
function Wait-Until([scriptblock]$cond, [int]$seconds, [string]$what) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    while ($t.Elapsed.TotalSeconds -lt $seconds) { if (& $cond) { Write-Host "ok: $what ($([int]$t.Elapsed.TotalSeconds) s)"; return }; Start-Sleep -Milliseconds 700 }
    throw "FAIL: $what (waited $seconds s)"
}
function G {
    # git -C <first argument> <the rest>; no named parameters, so "-D" reaches git.
    $rest = @($args | Select-Object -Skip 1)
    $a = @("-C", $args[0], "-c", "user.email=ci@example.com", "-c", "user.name=ci") + $rest
    & git @a
    if ($LASTEXITCODE -ne 0) { throw "git $($rest -join ' ') failed" }
}

New-Item -ItemType Directory -Force -Path $Work | Out-Null
$origin = Join-Path $Work "origin.git"
$seed = Join-Path $Work "seed"
$wt = Join-Path $Work "coach4-dashboard"
$dev = Join-Path $Work "dev"
$data = Join-Path $Work "spdata"
New-Item -ItemType Directory -Force -Path $data | Out-Null

# A repository holding this dashboard, as origin with branch coach4/dashboard.
& git init --quiet --bare $origin
New-Item -ItemType Directory -Force -Path (Join-Path $seed "coach4") | Out-Null
Copy-Item -Recurse -Force $dash (Join-Path $seed "coach4" "dashboard")
& git init --quiet $seed
G $seed checkout --quiet -b coach4/dashboard
G $seed add -A
G $seed commit --quiet -m "dashboard as tested"
G $seed push --quiet $origin coach4/dashboard
& git clone --quiet $origin $wt
G $wt checkout --quiet --detach origin/coach4/dashboard
$wtDash = Join-Path $wt "coach4" "dashboard"
$before = (& git -C $wt rev-parse --short HEAD).Trim()

# A newer commit on origin.
& git clone --quiet --branch coach4/dashboard $origin $dev
Add-Content -Path (Join-Path $dev "coach4" "dashboard" "README.md") -Value "`nA newer dashboard (CI test)."
G $dev commit --quiet -am "test: newer dashboard"
G $dev push --quiet origin coach4/dashboard
$after = (& git -C $dev rev-parse --short HEAD).Trim()

# The updater sees it (a fetch only; no files change).
& $Shell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $wtDash "update_dashboard.ps1") -Repo $Sim -Data $data -Out $wtDash -Once -FetchMinutes 1 | Out-Null
$js = Get-Content -Raw (Join-Path $wtDash "data.js")
$d = ($js.Substring($js.IndexOf("=") + 1).TrimEnd().TrimEnd(';')) | ConvertFrom-Json
Check ($d.ai.version.current -eq $before -and $d.ai.version.latest -eq $after -and $d.ai.version.behind -eq 1) "the updater reports one newer commit"
Check ($d.ai.version.changes[0].subject -eq "test: newer dashboard") "it lists what changed"
Check ((& git -C $wt rev-parse --short HEAD).Trim() -eq $before) "checking for an update changed nothing"

$base = "http://127.0.0.1:$Port"
$ctlArgs = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ('"' + (Join-Path $wtDash "control_server.ps1") + '"'), "-Repo", ('"' + $Sim + '"'),
    "-Data", ('"' + $data + '"'), "-DatagenRepo", ('"' + (Join-Path $Work "none") + '"'), "-Port", "$Port", "-Out", ('"' + $wtDash + '"'), "-StopOthers")
if ($IsWindows) { Start-Process -FilePath $Shell -ArgumentList $ctlArgs -WindowStyle Hidden | Out-Null } else { Start-Process -FilePath $Shell -ArgumentList $ctlArgs | Out-Null }
try {
    Wait-Until { try { (Invoke-WebRequest -Uri "$base/control/version" -UseBasicParsing -SkipHttpErrorCheck).StatusCode -eq 200 } catch { $false } } 30 "the control helper answers"
    $v0 = Invoke-RestMethod -Uri "$base/control/version"
    Check ($v0.commit -eq $before) "the helper reports the current commit"
    $page = (Invoke-WebRequest -Uri "$base/" -UseBasicParsing).Content
    $null = $page -match 'name="coach-control" content="([0-9a-f]{32})"'
    $h = @{ "X-Coach-Token" = $Matches[1] }
    function Press { $r = Invoke-WebRequest -Uri "$base/control/update" -Method Post -Body "{}" -ContentType "application/json" -Headers $h -SkipHttpErrorCheck -UseBasicParsing; [pscustomobject]@{ Code = [int]$r.StatusCode; Body = ($r.Content | ConvertFrom-Json) } }

    $r = Invoke-WebRequest -Uri "$base/control/update" -Method Post -Body "{}" -ContentType "application/json" -SkipHttpErrorCheck -UseBasicParsing
    Check ([int]$r.StatusCode -eq 403) "an update press without the key is refused"

    Add-Content -Path (Join-Path $wtDash "README.md") -Value "local edit"
    $r = Press
    Check ($r.Code -eq 409 -and $r.Body.message -match "local changes") "Update is refused with local changes"
    G $wt checkout --quiet -- coach4/dashboard/README.md

    G $wt checkout --quiet -b some-other-branch
    $r = Press
    Check ($r.Code -eq 409 -and $r.Body.message -match "some-other-branch") "Update is refused on another branch"
    G $wt checkout --quiet --detach
    G $wt branch --quiet -D some-other-branch
    Check ((& git -C $wt rev-parse --short HEAD).Trim() -eq $before) "the refusals changed nothing"

    $r = Press
    Check ($r.Code -eq 200 -and $r.Body.ok -and $r.Body.restarting -and $r.Body.commit -eq $after) "Update checks out the newer commit"
    Check ((& git -C $wt rev-parse --short HEAD).Trim() -eq $after) "the dashboard folder is on the newer commit"
    Check (((& git -C $wt status --porcelain --untracked-files=no) | Out-String).Trim() -eq "") "with no local changes"
    Check ((Get-Content -Raw (Join-Path $wtDash "README.md")) -match "A newer dashboard") "the new files are in place"
    Wait-Until { try { $v = Invoke-RestMethod -Uri "$base/control/version"; $v.commit -eq $after -and $v.pid -ne $v0.pid } catch { $false } } 60 "a new helper answers on the newer commit"
    $dataJs = Join-Path $wtDash "data.js"
    $stamp = (Get-Item $dataJs).LastWriteTimeUtc
    Wait-Until { @(Get-ScriptProcessIds "update_dashboard.ps1").Count -ge 1 } 30 "the updater was started again"
    # The new helper has a new key: the reloaded page carries it.
    $page = (Invoke-WebRequest -Uri "$base/" -UseBasicParsing).Content
    $null = $page -match 'name="coach-control" content="([0-9a-f]{32})"'
    Check ($Matches[1] -ne $h["X-Coach-Token"]) "the new helper has a new key"
    $h = @{ "X-Coach-Token" = $Matches[1] }
    $r = Press
    Check ($r.Code -eq 200 -and -not $r.Body.restarting) "a second press says it is up to date"
    Write-Host "All update checks passed."
} finally {
    foreach ($n in @("control_server.ps1", "update_dashboard.ps1", "restart_dashboard.ps1")) {
        foreach ($id in (Get-ScriptProcessIds $n)) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
    }
}
