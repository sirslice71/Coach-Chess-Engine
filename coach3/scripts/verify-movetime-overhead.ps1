param([string]$OutputDirectory, [switch]$IdleConfirmed)
$ErrorActionPreference = 'Stop'
if (-not $IdleConfirmed) { throw 'Deadline verification requires -IdleConfirmed; builds and timed probes must not overlap other matches.' }
$root = Split-Path -Parent $PSScriptRoot
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $root ('artifacts\movetime-overhead\' + (Get-Date -Format 'yyyyMMdd-HHmmss-fffffff')) }
$OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $OutputDirectory) { throw 'A new output directory is required.' }
$played = Join-Path $root 'artifacts\quiet-history\20261215-060449-7850800\binaries'
$preserved = @{
    'target\release\coach.exe' = '28EFAF46427635BC80337AF8B4460DD75F4D647750E7E37ADC90644738912F1A'
    'artifacts\binaries\coach-ordering-candidate.exe' = '57F9342FE97A0EF18207EBAB267A04761EBBAD805D5C9F9F7EB17A21BF96EED4'
    'artifacts\quiet-history\20261215-060449-7850800\binaries\coach-pvs-control.exe' = '5C3803DCF78D982BB703CA29B4BAC9978D6B29D75C3D82789AB3831942B501FD'
    'artifacts\quiet-history\20261215-060449-7850800\binaries\coach-pvs-history.exe' = 'A5A61D40E774E78A714FEEFBC23A058EFDBC373516A75650A306F0942D324E57'
}
function Test-Preserved {
    foreach ($path in $preserved.Keys) {
        if ((Get-FileHash -LiteralPath (Join-Path $root $path) -Algorithm SHA256).Hash -ne $preserved[$path]) { throw "Preserved executable differs: $path" }
    }
}
Test-Preserved
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$binaries = Join-Path $OutputDirectory 'binaries'
New-Item -ItemType Directory -Path $binaries | Out-Null
$status = Join-Path $OutputDirectory 'status.txt'
'INCOMPLETE' | Set-Content -LiteralPath $status
$cargo = Join-Path $HOME '.cargo\bin\cargo.exe'
$process = [Diagnostics.Process]::GetCurrentProcess()
$oldPriority = $process.PriorityClass
$environment = @{}
foreach ($name in @('CARGO_TARGET_DIR','CARGO_BUILD_JOBS','RUST_TEST_THREADS','RUSTFLAGS')) { $environment[$name] = [Environment]::GetEnvironmentVariable($name,'Process') }
function Invoke-Cargo([string[]]$Arguments, [string]$Log) {
    & $cargo @Arguments *> (Join-Path $OutputDirectory $Log)
    if ($LASTEXITCODE -ne 0) { throw "Cargo failed: $Log" }
}
Push-Location -LiteralPath $root
try {
    $process.PriorityClass = 'BelowNormal'
    $env:CARGO_TARGET_DIR = Join-Path $root 'target\deadline-audit-verify'
    $env:CARGO_BUILD_JOBS = '1'
    $env:RUST_TEST_THREADS = '1'
    $env:RUSTFLAGS = ''
    Write-Output "Artifacts: $OutputDirectory"
    & (Join-Path $PSScriptRoot 'verify.ps1') *> (Join-Path $OutputDirectory 'default-verify.log')
    $default = Join-Path $binaries 'coach-default.exe'
    $lab = Join-Path $binaries 'coach-lab.exe'
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination $default
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach-lab.exe') -Destination $lab
    & (Join-Path $PSScriptRoot 'compare-search.ps1') -Reference (Join-Path $root 'artifacts\binaries\coach-ordering-candidate.exe') -Candidate $default -Lab $lab -Depth 3 -OutputDirectory (Join-Path $OutputDirectory 'default-preservation') *> (Join-Path $OutputDirectory 'default-preservation.log')
    $variants = @(
        @{ name='reference'; features='pvs,movetime-overhead'; original='coach-pvs-control.exe' },
        @{ name='candidate'; features='pvs,quiet-history,movetime-overhead'; original='coach-pvs-history.exe' }
    )
    $identities = @()
    foreach ($variant in $variants) {
        $name = $variant.name
        Write-Output "Release tests, Clippy and isolated build: $name"
        Invoke-Cargo -Arguments @('test','--release','--locked','--features',$variant.features) -Log "$name-tests.log"
        Invoke-Cargo -Arguments @('clippy','--all-targets','--locked','--features',$variant.features,'--','-D','warnings') -Log "$name-clippy.log"
        Invoke-Cargo -Arguments @('build','--release','--locked','--bin','coach','--features',$variant.features) -Log "$name-build.log"
        $exe = Join-Path $binaries "coach-$name.exe"
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination $exe
        foreach ($depth in @(3,4)) {
            & (Join-Path $PSScriptRoot 'compare-search.ps1') -Reference (Join-Path $played $variant.original) -Candidate $exe -Lab $lab -Depth $depth -OutputDirectory (Join-Path $OutputDirectory "$name-preservation-d$depth") *> (Join-Path $OutputDirectory "$name-preservation-d$depth.log")
        }
        $identities += [ordered]@{ role=$name; path=$exe; features=$variant.features; sha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash }
    }
    Invoke-Cargo -Arguments @('test','--locked','--lib','--features','profile,pvs,quiet-history,movetime-overhead,throughput-experiments,reference-ordering') -Log 'compatibility-tests.log'
    Invoke-Cargo -Arguments @('clippy','--all-targets','--locked','--features','profile,pvs,quiet-history,movetime-overhead,throughput-experiments,reference-ordering','--','-D','warnings') -Log 'compatibility-clippy.log'
    Test-Preserved
    [ordered]@{
        recordedUtc=[DateTime]::UtcNow.ToString('o'); binaries=$identities; lab=$lab
        defaultFeatures=@(); experimentalFeature='movetime-overhead'
        policy='Fixed movetime only: saturating subtraction of configured Move Overhead; all other policies unchanged.'
        exactComparisons=100; depths=@(3,4); timingEligible=$false
        sourceFiles=@(Get-FileHash -LiteralPath Cargo.toml,src\uci.rs,tests\uci.rs,src\search.rs -Algorithm SHA256 | Select-Object Path,Hash)
        cargoVersion=(& $cargo --version)
        interpretation='Correctness and exact untimed preservation only. Timed probes and full-game reliability are separate gates.'
    } | ConvertTo-Json -Depth 7 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'manifest.json') -Encoding UTF8
    'PASS: default and both reserve variants; 100 exact fixed-depth comparisons; compatibility tests. Deadline probes pending.' | Set-Content -LiteralPath $status
    Write-Output "PASS; artifacts: $OutputDirectory"
}
catch { ('FAIL: ' + $_.Exception.Message) | Set-Content -LiteralPath $status; throw }
finally {
    foreach ($name in $environment.Keys) { [Environment]::SetEnvironmentVariable($name,$environment[$name],'Process') }
    $process.PriorityClass = $oldPriority
    Pop-Location
}
