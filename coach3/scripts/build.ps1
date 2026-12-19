param([switch]$Native, [switch]$Pext)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$cargo = Join-Path $HOME '.cargo\bin\cargo.exe'
if (-not (Test-Path -LiteralPath $cargo)) {
    $cargo = (Get-Command cargo -ErrorAction Stop).Source
}
$oldFlags = $env:RUSTFLAGS
Push-Location -LiteralPath $root
try {
    if ($Pext -and -not $Native) { throw '-Pext requires -Native for this local-only build.' }
    if ($Native) { $env:RUSTFLAGS = (($oldFlags + ' -C target-cpu=native').Trim()) }
    $buildArgs = @('build', '--release', '--locked', '--no-default-features')
    if ($Pext) { $buildArgs += @('--features', 'pext') }
    & $cargo @buildArgs
    if ($LASTEXITCODE -ne 0) { throw "Cargo build failed ($LASTEXITCODE)" }
    $targetRoot = if ($env:CARGO_TARGET_DIR) {
        if ([IO.Path]::IsPathRooted($env:CARGO_TARGET_DIR)) { $env:CARGO_TARGET_DIR } else { Join-Path $root $env:CARGO_TARGET_DIR }
    } else { Join-Path $root 'target' }
    $exe = Join-Path $targetRoot 'release\coach.exe'
    $artifacts = Join-Path $root 'artifacts'
    New-Item -ItemType Directory -Force -Path $artifacts | Out-Null
    [ordered]@{
        recordedUtc = [DateTime]::UtcNow.ToString('o')
        native = [bool]$Native
        pext = [bool]$Pext
        rustFlags = $env:RUSTFLAGS
        sha256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
        command = 'cargo ' + ($buildArgs -join ' ')
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $artifacts 'last-build.json') -Encoding UTF8
    Write-Output $exe
}
finally { $env:RUSTFLAGS = $oldFlags; Pop-Location }
