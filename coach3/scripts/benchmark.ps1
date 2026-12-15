param([ValidateRange(1, 10)][int]$Depth = 5)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'target\release\coach.exe'
if (-not (Test-Path -LiteralPath $exe)) { throw 'Build first: .\scripts\build.ps1' }
$artifacts = Join-Path $root 'artifacts'
New-Item -ItemType Directory -Force -Path $artifacts | Out-Null
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$out = Join-Path $artifacts "bench-$stamp.tsv"
& $exe bench $Depth | Tee-Object -FilePath $out
if ($LASTEXITCODE -ne 0) { throw "Benchmark failed ($LASTEXITCODE)" }
Get-FileHash -LiteralPath $exe -Algorithm SHA256
$rustc = Join-Path $HOME '.cargo\bin\rustc.exe'
$cpu = Get-ItemPropertyValue -LiteralPath 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0' -Name ProcessorNameString
$metadata = [ordered]@{
    recordedUtc = [DateTime]::UtcNow.ToString('o')
    executable = $exe
    sha256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
    searchDepth = $Depth
    hashMb = 32
    searchThreads = 1
    cpu = $cpu.Trim()
    rustc = (& $rustc --version)
    results = [IO.Path]::GetFileName($out)
    buildFlags = 'Not inferred from binary; record the build command alongside results.'
}
$buildFile = Join-Path $artifacts 'last-build.json'
if (Test-Path -LiteralPath $buildFile) {
    $build = Get-Content -LiteralPath $buildFile -Raw | ConvertFrom-Json
    if ($build.sha256 -eq $metadata.sha256) { $metadata.build = $build }
}
$metadata | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $artifacts "bench-$stamp.json") -Encoding UTF8
Write-Output "Saved: $out"
