param([string]$Pack, [string]$Root, [string]$Given)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
. (Join-Path $Pack 'finetune_helpers.ps1')
foreach ($file in (Get-FinetuneSources $Given $Root)) {
    Write-Output "POOL_PATH $file"
}
