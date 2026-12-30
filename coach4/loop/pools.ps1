param([string]$Pack, [string]$Root, [string]$Given, [switch]$Lc0)
$ErrorActionPreference = 'Stop'
. (Join-Path $Pack 'finetune_helpers.ps1')
foreach ($file in (Get-FinetuneSources $Given $Root -Lc0:$Lc0)) {
    # Preserve Unicode without changing the console inherited by later stages.
    Write-Output ('POOL_B64 ' + [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($file)))
}
