param([Parameter(Mandatory)][string]$Engine,
      [Parameter(Mandatory)][ValidateSet('teacher','coach','opponent')][string]$Mode,
      [string]$Net)
$ErrorActionPreference = 'Stop'
$arguments = @($Engine,$Mode)
if ($Mode -eq 'coach') { $arguments += $Net }
$reply = & python -B (Join-Path $PSScriptRoot 'uci_probe.py') @arguments
if ($LASTEXITCODE -ne 0) { throw "UCI preflight failed for $Engine. $($reply -join ' ')" }
$reply -join [Environment]::NewLine
