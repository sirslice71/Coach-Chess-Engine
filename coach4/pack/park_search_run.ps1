<#
Log the newest run of one search option, stopped early by hand, as parked
(or dropped) in ELO-HISTORY: the shared pack and the worktree's own history.

It finds the newest matches\search-option-<option>-* folder in the
search-audit worktree (made by RUN_SEARCH_OPTION_SPRT.cmd), reads the last
result fastchess printed in its match.log, and writes the row under the same
id the launcher uses, so it replaces any row the launcher left after Ctrl+C.

Run (Command Prompt):
  cd /d G:\coach4 && powershell -NoProfile -ExecutionPolicy Bypass -File coach4\pack\park_search_run.ps1 -Option ProbCut
Options: -Status parked|dropped  -Worktree G:\coach4-search-audit  -Note <text>
#>
param(
    [Parameter(Mandatory = $true)][string]$Option,
    [ValidateSet("parked", "dropped")][string]$Status = "parked",
    [string]$Worktree = "G:\coach4-search-audit",
    [string]$Note = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$wtPack = Join-Path $Worktree "coach4\pack"
$prefix = "search-option-" + $Option.ToLower() + "-"
$session = Get-ChildItem -LiteralPath (Join-Path $wtPack "matches") -Directory -Filter "$prefix*" -ErrorAction SilentlyContinue |
    Sort-Object Name | Select-Object -Last 1
if (-not $session) { throw "No $prefix* run in $(Join-Path $wtPack 'matches')" }
$stamp = $session.Name.Substring($prefix.Length)
$fast = Join-Path $session.FullName "fast_8p01"
$log = Join-Path $fast "match.log"
if (-not (Test-Path -LiteralPath $log)) { throw "No match.log in $fast" }
$text = Get-Content -Raw -LiteralPath $log
function Last([string]$pattern) {
    $m = [regex]::Matches($text, $pattern)
    if (-not $m.Count) { throw "Could not find '$pattern' in $log" }
    return $m[$m.Count - 1]
}
$elo = Last '(?m)^\s*Elo:\s*(-?[\d.]+)\s*\+/-\s*([\d.]+)'
$games = Last '(?m)^\s*Games:\s*(\d+),\s*Wins:\s*\d+,\s*Losses:\s*\d+,\s*Draws:\s*\d+,\s*Points:\s*[\d.]+\s*\(([\d.]+)\s*%\)'
$llr = Last '(?m)^\s*LLR:\s*(-?[\d.]+)'
$id = "search-$Option-$stamp-fast"
$eloText = "$($elo.Groups[1].Value) +/- $($elo.Groups[2].Value)"
$verdict = "stopped early by hand: SPRT 0 to 3 undecided, LLR $($llr.Groups[1].Value)"
if (-not $Note) { $Note = "Stopped with Ctrl+C; $($session.FullName)" }
Write-Host "$Option, $($games.Groups[1].Value) games, $($games.Groups[2].Value)%, Elo $eloText, LLR $($llr.Groups[1].Value): logging as $Status under $id"
foreach ($h in @((Join-Path $here "history"), (Join-Path $wtPack "history")) | Select-Object -Unique) {
    if (Test-Path -LiteralPath $h) {
        & (Join-Path $here "elo_history.ps1") -AddRow -HistoryDir $h -Id $id -Kind "search option SPRT" -What "$Option ON" `
            -Baseline "same exe, all new options OFF" -TC "8+0.1" -Games $games.Groups[1].Value -Score "$($games.Groups[2].Value)%" `
            -EloText $eloText -Verdict $verdict -Status $Status -Note $Note -Quiet
        Write-Host "Logged in $h"
    }
}
