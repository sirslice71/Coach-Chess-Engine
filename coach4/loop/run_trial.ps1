[CmdletBinding()]
param([switch]$SirApproved, [switch]$WaitForLabels)
$ErrorActionPreference = 'Stop'
if (!$SirApproved) { throw 'Use -SirApproved to run the three-candidate trial.' }
$options = @('--shell', (Get-Process -Id $PID).Path, '--parent', "$PID", '--approved')
if ($WaitForLabels) { $options += '--wait' }
& python -B -u (Join-Path $PSScriptRoot 'lc0_trial.py') @options
exit $LASTEXITCODE
