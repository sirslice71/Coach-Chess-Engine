<#
Coach 4.0 search re-tune check: the re-tune engine with the tuned settings
against the same engine with today's settings, same net, so the settings
are the only difference. The tuned settings come from a finished tune (its
TUNE-RESULTS.txt says round N of N): the newest one, or the one for -Net.
An unfinished tune is refused. -Options "Tune_A=1;Tune_B=2" tests given
values instead, with -Net for the net.

Rules: fastchess, 8moves_v3 in random order, Hash 16, OpeningVariety off,
18 games at once, SPRT elo0=0 elo1=10 (normalized Elo, 5% error each way),
stopping when it decides: at most 4,000 games (2,000 opening pairs) at
quick time controls such as 8+0.1 (Sir, Dec 19), 1,500 games at 60+0.6. At
the cap without a decision the result is UNDECIDED, which is not a pass. It
first plays 2 games to check the clock (the first go must show the base plus
one increment, wtime 8100 at 8+0.1, 60600 at 60+0.6) and stops if it is
wrong; the line is saved in clock-check.txt in the match folder. Any game
Coach loses on time is flagged in SUMMARY.txt.

Run: RUN_TUNE_CHECK_8s.cmd, then RUN_TUNE_CHECK_60s.cmd if it passes.
#>
param(
    [string]$TC = "8+0.1",
    [int]$Concurrency = 18,
    [int]$Pairs = 0,
    [string]$Sprt = "elo0=0 elo1=10 alpha=0.05 beta=0.05",
    [string]$Options = "",
    [string]$Net = ""
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
# Game cap (Sir, Dec 19): 4,000 games at quick time controls (base under
# 30 s), 1,500 at 60+0.6 and slower, unless -Pairs is given.
if ($Pairs -le 0) {
    $baseSeconds = 0.0
    $null = [double]::TryParse(($TC -split '\+')[0], [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$baseSeconds)
    $Pairs = if ($baseSeconds -gt 0 -and $baseSeconds -lt 30) { 2000 } else { 750 }
}
$tuneDir = Join-Path $here "search-tune"
$exe = Join-Path $tuneDir "coach4-tune.exe"
if (-not (Test-Path $exe)) { throw "No re-tune engine yet: run RUN_SEARCH_TUNE.cmd first." }
if (Get-Process coach4-spsa -ErrorAction SilentlyContinue) {
    throw "The tuner (coach4-spsa) is still running. Run the check once it prints 'Finished', so the two don't share the PC."
}

# Finished tunes: TUNE-RESULTS.txt says "round N of N".
$finished = @()
foreach ($r in Get-ChildItem -Path $tuneDir -Filter TUNE-RESULTS.txt -Recurse -ErrorAction SilentlyContinue) {
    $head = Get-Content $r.FullName | Select-Object -First 1
    if ($head -match 'round (\d+) of (\d+)' -and $Matches[1] -eq $Matches[2]) { $finished += $r }
}
$wantFolder = if ($Net) { "run-" + (Get-FileHash -Algorithm SHA256 (Resolve-Path $Net).Path).Hash.ToLower().Substring(0, 8) } else { "" }
$results = $finished | Where-Object { -not $wantFolder -or $_.Directory.Name -eq $wantFolder } |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $Options) {
    if (-not $results) {
        $any = Get-ChildItem -Path $tuneDir -Filter TUNE-RESULTS.txt -Recurse -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
        $what = if ($any) { " $($any.FullName) says: $(Get-Content $any.FullName | Select-Object -First 1)" } else { "" }
        throw "No finished tune$(if ($Net) { " for $Net" }) yet: wait for the tuner to print 'Finished'.$what"
    }
    $Options = (Get-Content $results.FullName | Where-Object { $_ -match '^Tune_' } | Select-Object -Last 1)
    if (-not $Options) { throw "No settings line in $($results.FullName)" }
    Write-Host "Tuned settings from $($results.FullName)" -ForegroundColor Cyan
    Get-Content $results.FullName | Select-Object -First 2 | ForEach-Object { Write-Host $_ -ForegroundColor Cyan }
    # The engine must be the build the tune ran with (recorded in state.txt
    # by tuners from report 26 on; older runs did not record it).
    $state = Join-Path $results.DirectoryName "state.txt"
    $tunedSha = if (Test-Path $state) { (Get-Content $state | Where-Object { $_ -like "key engine sha256 = *" } | Select-Object -First 1) -replace '^key engine sha256 = ', '' } else { "" }
    if ($tunedSha -and $tunedSha -ne (Get-FileHash -Algorithm SHA256 $exe).Hash.ToLower()) {
        throw "$exe is not the build that tune ran with (it was rebuilt since). Run RUN_SEARCH_TUNE.cmd once more to rebuild it from the same code, or check out the code the tune ran with."
    }
}
# The net the run tuned with (the run folder is named after it), or -Net.
$config = if ($results) { Join-Path $results.DirectoryName "config.txt" } else { "" }
$net = if ($Net) { (Resolve-Path $Net).Path } elseif ($config -and (Test-Path $config)) { ((Get-Content $config | Where-Object { $_ -like "net *" } | Select-Object -First 1) -replace '^net ', '') } else { "" }
if (-not $net -or -not (Test-Path $net -PathType Leaf)) { throw "Could not find the net the settings were tuned with ($net)." }
$netSha = (Get-FileHash -Algorithm SHA256 $net).Hash.ToLower()
$netTag = $netSha.Substring(0, 8)
# The net must be the one the tune ran with: state.txt's "net sha256" (tuners
# from report 26 on), else the run folder's name (run-<first 8 of its SHA>).
if ($results) {
    $state = Join-Path $results.DirectoryName "state.txt"
    $tunedNet = if (Test-Path $state) { (Get-Content $state | Where-Object { $_ -like "key net sha256 = *" } | Select-Object -First 1) -replace '^key net sha256 = ', '' } else { "" }
    $folder = $results.Directory.Name
    # Where the tune's net was (config.txt), for the message (report 35 S1).
    $tuneNetPath = if ($config -and (Test-Path $config)) { ((Get-Content $config | Where-Object { $_ -like "net *" } | Select-Object -First 1) -replace '^net ', '') } else { "" }
    $fix = if ($Net) { "Run without -Net, or give -Net $tuneNetPath" } else { "Put the tune's net back at $tuneNetPath" }
    if ($tunedNet -and $tunedNet.Trim() -ne $netSha) {
        throw "$net (SHA-256 $netSha) is not the net that tune ran with (SHA-256 $($tunedNet.Trim())). $fix."
    }
    if (-not $tunedNet -and $folder -match '^run-([0-9a-f]{8})$' -and $Matches[1] -ne $netTag) {
        throw "$net (SHA-256 starting $netTag) is not the net that tune ran with (its folder is $folder). $fix."
    }
    if (-not $tunedNet -and $folder -notmatch '^run-[0-9a-f]{8}$') {
        # Report 35 S2: say so rather than skip the check silently.
        Write-Host "Net not checked: $folder has no net SHA-256 in state.txt and is not named run-<SHA>. Make sure $net is the net the tune used." -ForegroundColor Yellow
    }
}
Write-Host "Net: $net (SHA-256 $netSha)" -ForegroundColor Cyan

$probe = "uci`nquit`n" | & $exe 2>&1 | Out-String
if ($probe -notmatch "option name Tune_") { throw "$exe is not a re-tune engine." }
$optHash = [BitConverter]::ToString((New-Object Security.Cryptography.SHA256Managed).ComputeHash([Text.Encoding]::UTF8.GetBytes($Options))).Replace("-", "").Substring(0, 8).ToLower()

Copy-Item -Force $exe (Join-Path $here "coach4-tune-check.exe")
& (Join-Path $here "run_pack.ps1") -TC $TC `
    -CandidateExe "coach4-tune-check.exe" -CandidateName "tuned" -CandidateOption "EvalFile=$net;$Options" `
    -BaselineExe "coach4-tune-check.exe" -BaselineName "current" -BaselineOption "EvalFile=$net" `
    -Tag "tune_$($netTag)_$optHash" -Concurrency $Concurrency -Pairs $Pairs -Sprt $Sprt -Unattended -ClockCheck
