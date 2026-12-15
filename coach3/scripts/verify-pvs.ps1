param([string]$OutputDirectory)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
if (-not $OutputDirectory) { $OutputDirectory=Join-Path $root ('artifacts\pvs\'+(Get-Date -Format 'yyyyMMdd-HHmmss-fffffff')) }
$OutputDirectory=[IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $OutputDirectory) { throw 'PVS verification requires a new output directory.' }
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$binaries=Join-Path $OutputDirectory 'binaries'
New-Item -ItemType Directory -Path $binaries | Out-Null
$cargo=Join-Path $HOME '.cargo\bin\cargo.exe'
$process=[Diagnostics.Process]::GetCurrentProcess()
$oldPriority=$process.PriorityClass
$names=@('CARGO_TARGET_DIR','CARGO_BUILD_JOBS','RUST_TEST_THREADS','RUSTFLAGS')
$oldEnvironment=@{}
foreach ($name in $names) { $oldEnvironment[$name]=[Environment]::GetEnvironmentVariable($name,'Process') }
function Invoke-Cargo([string[]]$Arguments,[string]$Log) {
    & $cargo @Arguments *> (Join-Path $OutputDirectory $Log)
    if ($LASTEXITCODE -ne 0) { throw "Cargo failed: $Log" }
}
$status=Join-Path $OutputDirectory 'status.txt'
'INCOMPLETE' | Set-Content -LiteralPath $status
Push-Location -LiteralPath $root
try {
    $process.PriorityClass='BelowNormal'
    $env:CARGO_BUILD_JOBS='1'
    $env:RUST_TEST_THREADS='1'
    $env:RUSTFLAGS=''
    $env:CARGO_TARGET_DIR=Join-Path $root 'artifacts\target\pvs'
    Write-Output "Artifacts: $OutputDirectory"
    Write-Output 'Full default verification, isolated from active executables.'
    & (Join-Path $PSScriptRoot 'verify.ps1') *> (Join-Path $OutputDirectory 'default-verify.log')
    $control=Join-Path $binaries 'coach-control.exe'
    $lab=Join-Path $binaries 'coach-lab.exe'
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination $control
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach-lab.exe') -Destination $lab
    & (Join-Path $PSScriptRoot 'compare-search.ps1') -Reference (Join-Path $root 'artifacts\binaries\coach-ordering-candidate.exe') -Candidate $control -Lab $lab -Depth 3 -OutputDirectory (Join-Path $OutputDirectory 'default-v-preserved') *> (Join-Path $OutputDirectory 'default-compare.log')
    Write-Output 'Full PVS release tests, Clippy and uninstrumented build.'
    Invoke-Cargo -Arguments @('test','--release','--locked','--features','pvs','--','--test-threads=1') -Log 'pvs-release-tests.log'
    Invoke-Cargo -Arguments @('clippy','--all-targets','--locked','--features','pvs','--','-D','warnings') -Log 'pvs-clippy.log'
    Invoke-Cargo -Arguments @('build','--release','--locked','--bin','coach','--features','pvs') -Log 'pvs-build.log'
    $candidate=Join-Path $binaries 'coach-pvs.exe'
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination $candidate
    foreach ($depth in @(3,4)) {
        Write-Output "Independent UCI score/optimal-root gate at depth $depth."
        & $lab compare-policy $control $candidate (Join-Path $OutputDirectory "policy-d$depth") --depth $depth *> (Join-Path $OutputDirectory "policy-d$depth.log")
        if ($LASTEXITCODE -ne 0) { throw "PVS policy comparison failed at depth $depth." }
    }
    Write-Output 'Checking compatibility switches and PVS diagnostic counters.'
    Invoke-Cargo -Arguments @('test','--locked','--lib','--features','profile,pvs,throughput-experiments,reference-ordering','--','--test-threads=1') -Log 'compatibility-unit.log'
    Invoke-Cargo -Arguments @('clippy','--all-targets','--locked','--features','profile,pvs,throughput-experiments,reference-ordering','--','-D','warnings') -Log 'compatibility-clippy.log'
    Invoke-Cargo -Arguments @('build','--locked','--bin','coach','--features','profile,pvs') -Log 'profile-build.log'
    $suite=Join-Path $OutputDirectory 'pvs-suite-d3.tsv'
    $profile=Join-Path $OutputDirectory 'pvs-profile-d3.tsv'
    & $candidate suite 3 > $suite
    if ($LASTEXITCODE -ne 0) { throw 'Uninstrumented PVS suite failed.' }
    & (Join-Path $env:CARGO_TARGET_DIR 'debug\coach.exe') profile 3 > $profile
    if ($LASTEXITCODE -ne 0) { throw 'PVS counter profile failed.' }
    $a=@(Import-Csv -LiteralPath $suite -Delimiter "`t")
    $b=@(Import-Csv -LiteralPath $profile -Delimiter "`t")
    if ($a.Count -ne 20 -or $b.Count -ne 20 -or @(Compare-Object $a $b -Property id,depth,nodes,score,bestmove,pv).Count) { throw 'Profile instrumentation changed PVS search results.' }
    if (($b | Measure-Object pvs_scouts -Sum).Sum -le 0 -or ($b | Measure-Object pvs_researches -Sum).Sum -le 0) { throw 'PVS scouts/re-searches were not exercised.' }
    foreach ($depth in @(3,4)) {
        $referenceSuite=Join-Path $OutputDirectory "reference-raw-d$depth.tsv"
        $candidateSuite=Join-Path $OutputDirectory "pvs-raw-d$depth.tsv"
        & $control suite $depth > $referenceSuite
        if ($LASTEXITCODE -ne 0) { throw 'Raw reference score suite failed.' }
        & $candidate suite $depth > $candidateSuite
        if ($LASTEXITCODE -ne 0) { throw 'Raw PVS score suite failed.' }
        $referenceRows=@(Import-Csv -LiteralPath $referenceSuite -Delimiter "`t")
        $candidateRows=@(Import-Csv -LiteralPath $candidateSuite -Delimiter "`t")
        if ($referenceRows.Count -ne 20 -or $candidateRows.Count -ne 20 -or @(Compare-Object $referenceRows $candidateRows -Property id,depth,score).Count) { throw "Raw scores differ at depth $depth, before UCI mate conversion." }
    }
    [ordered]@{
        recordedUtc=[DateTime]::UtcNow.ToString('o'); timingEligible=$false; hashMb=32; threads=1; concurrency=1
        reference=[ordered]@{ path=$control; features=@(); sha256=(Get-FileHash $control -Algorithm SHA256).Hash }
        candidate=[ordered]@{ path=$candidate; features=@('pvs'); sha256=(Get-FileHash $candidate -Algorithm SHA256).Hash }
        labSha256=(Get-FileHash $lab -Algorithm SHA256).Hash; rustFlags=$env:RUSTFLAGS
        cargoVersion=(& $cargo --version); rustcVersion=(& (Join-Path (Split-Path -Parent $cargo) 'rustc.exe') --version)
        releaseProfileOverrides=@(Get-ChildItem Env:CARGO_PROFILE_RELEASE_* | Select-Object Name,Value)
        sourceFiles=@(Get-FileHash -LiteralPath Cargo.toml,src\search.rs,src\lab.rs,src\bench.rs -Algorithm SHA256 | Select-Object Path,Hash)
        interpretation='Fixed-depth correctness and node counts only; no timing, strength or acceptance claim.'
    } | ConvertTo-Json -Depth 7 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'manifest.json') -Encoding UTF8
    'PASS: default/PVS full release tests; strict default preservation; 40 policy comparisons with reference-forced bestmoves; compatibility tests and counter checks. Timing ineligible.' | Set-Content -LiteralPath $status
    Write-Output "PASS; artifacts: $OutputDirectory"
}
catch { ('FAIL: '+$_.Exception.Message) | Set-Content -LiteralPath $status; throw }
finally {
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name,$oldEnvironment[$name],'Process') }
    $process.PriorityClass=$oldPriority
    Pop-Location
}
