$ErrorActionPreference = 'Stop'
$cargo = Join-Path $HOME '.cargo\bin\cargo.exe'
if (-not (Test-Path -LiteralPath $cargo)) { $cargo = (Get-Command cargo -ErrorAction Stop).Source }
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    & $cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw 'Formatting check failed' }
    & $cargo clippy --all-targets --locked --no-default-features -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Clippy failed' }
    & $cargo test --release --locked --no-default-features
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
    $exe = & (Join-Path $PSScriptRoot 'build.ps1')
    Write-Output $exe
    $lab = Join-Path (Split-Path -Parent $exe) 'coach-lab.exe'
    & (Join-Path $PSScriptRoot 'test-match-runner.ps1') -Engine $exe -Lab $lab
    & (Join-Path $PSScriptRoot 'test-timing-report.ps1')
}
finally { Pop-Location }
