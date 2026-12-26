[CmdletBinding()]
param(
    [switch]$SirApproved,
    [switch]$Once,
    [string]$Config = (Join-Path $PSScriptRoot 'loop-config.json')
)
$ErrorActionPreference = 'Stop'
$options = @('--config', $Config, '--shell', (Get-Process -Id $PID).Path, '--parent', "$PID")
if ($Once) { $options += '--once' }
if ($SirApproved) { $options += '--approved' }
& python -B -u (Join-Path $PSScriptRoot 'controller.py') @options
exit $LASTEXITCODE
