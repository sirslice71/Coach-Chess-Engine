# Checks pc_health.ps1 without an NVIDIA card: a fake nvidia-smi on PATH
# prints one CSV line like the real one, and a busy child process must show
# up with its CPU % on the second reading.
#   pwsh -File pc_health_test.ps1 -Work <empty folder>
param([Parameter(Mandatory = $true)][string]$Work)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
New-Item -ItemType Directory -Force -Path $Work | Out-Null
$line = "NVIDIA GeForce RTX 3080, 87, 71, 6123, 10240, 245.31, 320.00, 64"
if ($env:OS -eq "Windows_NT") {
    Set-Content -Path (Join-Path $Work "nvidia-smi.cmd") -Value "@echo $line" -Encoding Ascii
} else {
    Set-Content -Path (Join-Path $Work "nvidia-smi") -Value "#!/bin/sh`necho '$line'"
    & chmod +x (Join-Path $Work "nvidia-smi")
}
$env:PATH = $Work + [IO.Path]::PathSeparator + $env:PATH
. (Join-Path $here "..\pc_health.ps1")
function Check([bool]$ok, [string]$what) { if (-not $ok) { Write-Host "FAIL: $what"; exit 1 } else { Write-Host "ok: $what" } }

$shell = (Get-Process -Id $PID).Path
$code = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes('$e = (Get-Date).AddSeconds(20); while ((Get-Date) -lt $e) { $x = 1 }'))
$busy = Start-Process -FilePath $shell -ArgumentList ("-NoProfile -EncodedCommand " + $code) -PassThru
try {
    $a = Get-PcHealth
    Check ($a.gpu.available -and $a.gpu.name -eq "NVIDIA GeForce RTX 3080") "GPU name from nvidia-smi"
    Check ($a.gpu.util -eq 87 -and $a.gpu.temp -eq 71 -and $a.gpu.memUsedMB -eq 6123 -and $a.gpu.memTotalMB -eq 10240 -and $a.gpu.powerW -eq 245.31 -and $a.gpu.powerLimitW -eq 320 -and $a.gpu.fan -eq 64) "GPU numbers"
    Start-Sleep -Seconds 4
    $b = Get-PcHealth
    $me = @($b.top | Where-Object { $_.name -eq $busy.ProcessName })
    Check ($me.Count -eq 1 -and $me[0].cpu -gt 1) ("busy program in the top list: " + (($b.top | ForEach-Object { "$($_.name) $($_.cpu)%" }) -join ", "))
    Check (@($b.history).Count -eq 2) "history keeps samples"
    if ($env:OS -eq "Windows_NT") {
        Check ($b.cpu.available -and $b.cpu.total -ge 0 -and $b.cpu.total -le 100) "CPU total"
        Check ($b.ram.totalGB -gt 0 -and $b.ram.usedGB -gt 0) "RAM"
        Check (@($b.disks | Where-Object { $_.drive -eq "C:" }).Count -eq 1) "disk C:"
        Check ($b.cpuTemp.available -or $b.cpuTemp.reason) "CPU temperature or the reason it is missing"
    } else {
        Check (-not $b.cpu.available -and $b.cpu.reason) "CPU says why it is missing off Windows"
    }
    $json = $b | ConvertTo-Json -Depth 6 -Compress
    Check ($json.Length -lt 20000) "small enough for data.js ($($json.Length) characters)"
} finally { try { Stop-Process -Id $busy.Id -Force } catch { } }
Write-Host "All PC health checks passed."
