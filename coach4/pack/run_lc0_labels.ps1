# Child of the loop-confirm supervisor, which already holds the history lock.
param([Parameter(Mandatory)][string]$Data)
$ErrorActionPreference = 'Stop'
& python -B -u (Join-Path $PSScriptRoot '../lc0/run.py') loop --data $Data
exit $LASTEXITCODE
