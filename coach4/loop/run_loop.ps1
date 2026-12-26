[CmdletBinding()]
param(
    [switch]$SirApproved,
    [switch]$Once,
    [switch]$RetryFailed,
    [string]$Config
)
$ErrorActionPreference = 'Stop'
if (-not $Config) { $Config = Join-Path $PSScriptRoot 'loop-config.json' }
$options = @('--config', $Config, '--shell', (Get-Process -Id $PID).Path, '--parent', "$PID")
if ($Once) { $options += '--once' }
if ($RetryFailed) { $options += '--retry-failed' }
if ($SirApproved) { $options += '--approved' }
& python -B -u (Join-Path $PSScriptRoot 'controller.py') @options
exit $LASTEXITCODE
