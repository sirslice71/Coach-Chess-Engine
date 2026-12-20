# Stand-in for Codex's run_datagen.ps1 in the dashboard's CI test. Same
# parameters the dashboard passes; starts the fake generator the way Codex's
# launcher does (Process.Start in the same console, wait in finally).
param([string]$Repo, [string]$BestNet, [string]$Data, [double]$Minutes = 0, [long]$MaxPositions = 0, [switch]$ResumeLatest)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath $BestNet)) { throw 'BEST_NET.txt missing' }
$out = Join-Path $Data ('selfplay\run-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
New-Item -ItemType Directory -Force -Path $out | Out-Null
Set-Content -LiteralPath (Join-Path $out 'INCOMPLETE') -Value 'open'
Set-Content -LiteralPath (Join-Path $out 'metadata.json') -Value '{"schema":1,"net_sha256":"a7109845c620e1d2f3","stockfish_name":"Stockfish 19 (fake)"}'
Write-Host "Output: $out. Ctrl+C stops new games and drains current work."
$info = New-Object System.Diagnostics.ProcessStartInfo
$info.FileName = Join-Path $Repo 'coach3\target\release\coach4-datagen.exe'
$info.UseShellExecute = $false
$info.EnvironmentVariables['FAKE_DATAGEN_OUT'] = $out
$process = [System.Diagnostics.Process]::Start($info)
try { $process.WaitForExit() } finally {
    if (-not $process.HasExited) { Write-Host 'Waiting for datagen to finish in-flight games...'; $process.WaitForExit() }
}
if ($process.ExitCode -ne 0) { throw "Datagen failed; INCOMPLETE output retained at $out" }
