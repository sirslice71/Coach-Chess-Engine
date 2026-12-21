# Checks that a coach4-trainer run started by hand (outside the overnight
# queue) is found from its command line and its own --out folder.
#   pwsh -File train_run_test.ps1 -Work <empty folder>
param([Parameter(Mandatory = $true)][string]$Work)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
function Check([bool]$ok, [string]$what) { if (-not $ok) { Write-Host "FAIL: $what"; exit 1 } else { Write-Host "ok: $what" } }
# Load the updater's functions without running it.
$src = [IO.File]::ReadAllText((Join-Path $here "..\update_dashboard.ps1"))
$start = $src.IndexOf("function Get-TrainerProcesses")
$end = $src.IndexOf("function Get-Training {")
function P { $p = $args[0]; for ($i = 1; $i -lt $args.Count; $i++) { $p = [IO.Path]::Combine($p, $args[$i]) }; return $p }
function Iso($t) { return $t.ToString("yyyy-MM-ddTHH:mm:ss", [Globalization.CultureInfo]::InvariantCulture) }
$Repo = Join-Path $Work "repo"
$overnight = Join-Path $Work "overnight"
function Read-Tail([string]$file, [int]$n) { return @(Get-Content -LiteralPath $file -Tail $n) }
function Read-Text([string]$file) { return [IO.File]::ReadAllText($file) }
. ([ScriptBlock]::Create($src.Substring($start, $end - $start)))

$out = Join-Path $Work "checkpoints-night"
New-Item -ItemType Directory -Force -Path $out | Out-Null
$t0 = (Get-Date).AddMinutes(-100)
foreach ($n in 10, 20) {
    $d = New-Item -ItemType Directory -Force -Path (Join-Path $out "q1536-2m-sb160-$n")
    $d.LastWriteTime = $t0.AddMinutes(4 * $n)
}
New-Item -ItemType Directory -Force -Path (Join-Path $out "other-net-30") | Out-Null
$cmd = '"C:\coach4\coach4\trainer\target\release\coach4-trainer.exe" train "G:\nnue-data\jan file.binpack+G:\nnue-data\feb.binpack" --id q1536-2m-sb160 --superbatches 160 --hidden 1536 --qb 128 --out "' + $out + '"'
$runs = Get-TrainerRuns @([pscustomobject]@{ pid = 42; started = $t0; commandLine = $cmd; exe = "" })
Check ($runs.Count -eq 1) "one run found"
$r = $runs[0]
Check ($r.id -eq "q1536-2m-sb160" -and $r.superbatches -eq 160 -and $r.hidden -eq "1536") "id, superbatches, width from the command line"
Check ($r.out -eq $out -and $r.checkpoint -eq 20) "newest checkpoint in its own --out folder"
# Checkpoints 10 superbatches and 40 minutes apart: 240 s each; 100 minutes in: about superbatch 25.
Check ($r.secondsPerSuperbatch -eq 240) ("time per superbatch from the checkpoints: " + $r.secondsPerSuperbatch)
Check ($r.superbatchEstimate -eq 25) ("estimated superbatch now: " + $r.superbatchEstimate)
Check ([math]::Abs(([datetime]::ParseExact($r.eta, "yyyy-MM-ddTHH:mm:ss", $null) - (Get-Date).AddSeconds(135 * 240)).TotalMinutes) -lt 2) ("finish time: " + $r.eta)
Check (($r.data -join "+") -eq "jan file.binpack+feb.binpack") ("data files: " + ($r.data -join "+"))
$none = Get-TrainerRuns @([pscustomobject]@{ pid = 43; started = $t0; commandLine = "coach4-trainer.exe count G:\nnue-data\feb.binpack"; exe = "" })
Check ($none.Count -eq 0) "a count run is not training"

# Before this run's second checkpoint: the speed of an earlier run of the same
# width (1536: quantised.bin of 2 x (768 + 1 + 2) x 1536 bytes) stands in.
$out2 = Join-Path $Work "night2"
foreach ($n in 10, 30) {
    $d = New-Item -ItemType Directory -Force -Path (Join-Path $out2 "q1536-w30-sb80-$n")
    [IO.File]::WriteAllBytes((Join-Path $d.FullName "quantised.bin"), (New-Object byte[] (2 * 771 * 1536)))
    $d.LastWriteTime = (Get-Date).AddDays(-2).AddMinutes(3 * $n)
}
$t1 = (Get-Date).AddMinutes(-31)
$cmd2 = 'coach4-trainer.exe train G:\nnue-data\jan.binpack --id q1536-new --superbatches 160 --hidden 1536 --out "' + $out2 + '"'
$r2 = (Get-TrainerRuns @([pscustomobject]@{ pid = 44; started = $t1; commandLine = $cmd2; exe = "" }))[0]
Check ($r2.checkpoint -eq 0 -and $r2.secondsPerSuperbatch -eq 180 -and $r2.speedFrom -eq "earlier run q1536-w30-sb80") ("speed from an earlier run: " + $r2.secondsPerSuperbatch + " s, " + $r2.speedFrom)
Check ($r2.superbatchEstimate -eq 10) ("estimate before the first checkpoint: " + $r2.superbatchEstimate)
Check ($r2.superbatchExact -eq $null) "no log, no exact count"

# A run whose output goes to a log in its --out folder: the exact superbatch.
Set-Content -Path (Join-Path $out2 "q1536-new-train.log") -Value @("superbatch 11 | time 1900s | running loss 0.0041", "superbatch 12 | time 2070s | running loss 0.0040")
$r3 = (Get-TrainerRuns @([pscustomobject]@{ pid = 44; started = $t1; commandLine = $cmd2; exe = "" }))[0]
Check ($r3.superbatchExact -eq 12) ("exact superbatch from the log: " + $r3.superbatchExact)

# The trainer's progress file wins over the log and the estimate.
$utc = (Get-Date).ToUniversalTime()
$pj = '{"id":"q1536-new","superbatch":14,"superbatches":160,"started_utc":"' + $utc.AddMinutes(-31).ToString("yyyy-MM-ddTHH:mm:ssZ") + '","updated_utc":"' + $utc.AddSeconds(-20).ToString("yyyy-MM-ddTHH:mm:ssZ") + '","seconds_last_superbatch":170.4,"loss":0.00401}'
Set-Content -Path (Join-Path $out2 "q1536-new.progress.json") -Value $pj
$r4 = (Get-TrainerRuns @([pscustomobject]@{ pid = 44; started = $t1; commandLine = $cmd2; exe = "" }))[0]
Check ($r4.superbatchExact -eq 14 -and $r4.progress.superbatches -eq 160 -and -not $r4.progress.stalled -and $r4.secondsPerSuperbatch -eq 170) ("exact from the progress file: " + ($r4.progress | ConvertTo-Json -Compress))
# Not updated for over 3 x 170 s: stalled.
$pj2 = $pj -replace '"updated_utc":"[^"]*"', ('"updated_utc":"' + $utc.AddSeconds(-600).ToString("yyyy-MM-ddTHH:mm:ssZ") + '"')
Set-Content -Path (Join-Path $out2 "q1536-new.progress.json") -Value $pj2
$r5 = (Get-TrainerRuns @([pscustomobject]@{ pid = 44; started = $t1; commandLine = $cmd2; exe = "" }))[0]
Check ($r5.progress.stalled) "stalled after 3 x the last superbatch time"

# The file as the trainer writes it at start (codex/coach4-datagen 5da9db3):
# pretty JSON, superbatch = start - 1, no time or loss yet.
$startFile = "{`n  ""id"": ""q1536-new"",`n  ""superbatch"": 0,`n  ""superbatches"": 160,`n  ""started_utc"": """ + $utc.ToString("yyyy-MM-ddTHH:mm:ssZ") + """,`n  ""updated_utc"": """ + $utc.ToString("yyyy-MM-ddTHH:mm:ssZ") + """,`n  ""seconds_last_superbatch"": 0.0,`n  ""loss"": null`n}`n"
Set-Content -Path (Join-Path $out2 "q1536-new.progress.json") -Value $startFile -NoNewline
$r6 = (Get-TrainerRuns @([pscustomobject]@{ pid = 44; started = $t1; commandLine = $cmd2; exe = "" }))[0]
Check ($r6.superbatchExact -eq 0 -and -not $r6.progress.stalled -and $r6.progress.loss -eq $null -and $r6.secondsPerSuperbatch -eq 180) ("the trainer's start file: " + ($r6.progress | ConvertTo-Json -Compress))
Write-Host "All training run checks passed."
