param($Sample,$Work)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../loop_status.ps1')
$file = Join-Path $Work 'test-status.json'
$first = Read-LoopStatus $file
if ($first.status -or $first.warning) { throw 'Expected not started' }
Copy-Item -LiteralPath $Sample -Destination $file
$valid = Read-LoopStatus $file
if ($valid.status.cycle -ne 6 -or $valid.warning) { throw 'Sample was not readable' }
$invalid = Get-Content -Raw -LiteralPath $Sample | ConvertFrom-Json
$invalid.lastResults.measure.elo = 'broken'
foreach ($broken in ($invalid | ConvertTo-Json -Depth 6),'', '{"cycle":1', '{}', '{"stage":"train","cycle":1}') {
    [IO.File]::WriteAllText($file,$broken)
    $saved = Read-LoopStatus $file
    if ($saved.status.cycle -ne 6 -or !$saved.warning) { throw 'Lost good snapshot' }
}
Remove-Item -LiteralPath $file
if ((Read-LoopStatus $file).status.cycle -ne 6) { throw 'Lost snapshot during replacement' }
Copy-Item -LiteralPath $Sample -Destination $file
if ((Read-LoopStatus $file).warning) { throw 'Warning failed to clear' }
