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
Write-Host "All training run checks passed."
