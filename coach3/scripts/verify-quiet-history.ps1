param([switch]$IdleConfirmed,[string]$OutputDirectory)
$ErrorActionPreference='Stop'
if (-not $IdleConfirmed) { throw 'Verification requires -IdleConfirmed. Do not build or search while CMD timing tests are running.' }
$root=Split-Path -Parent $PSScriptRoot
if (-not $OutputDirectory) { $OutputDirectory=Join-Path $root ('artifacts\quiet-history\'+(Get-Date -Format 'yyyyMMdd-HHmmss-fffffff')) }
$OutputDirectory=[IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Quiet-history verification requires a new output directory.' }
$cargo=Join-Path $HOME '.cargo\bin\cargo.exe'
$preserved=Join-Path $root 'artifacts\binaries\coach-ordering-candidate.exe'
$preservedPvs=Join-Path $root 'artifacts\pvs\first-pvs-20261214\binaries\coach-pvs.exe'
foreach ($file in @($cargo,$preserved,$preservedPvs)) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Required control/tool missing: $file" }
}
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$binaries=Join-Path $OutputDirectory 'binaries'
New-Item -ItemType Directory -Path $binaries | Out-Null
$process=[Diagnostics.Process]::GetCurrentProcess()
$oldPriority=$process.PriorityClass
$names=@('CARGO_TARGET_DIR','CARGO_BUILD_JOBS','RUST_TEST_THREADS','RUSTFLAGS')
$oldEnvironment=@{}
foreach ($name in $names) { $oldEnvironment[$name]=[Environment]::GetEnvironmentVariable($name,'Process') }
function Invoke-Cargo([string[]]$Arguments,[string]$Log) {
    & $cargo @Arguments *> (Join-Path $OutputDirectory $Log)
    if ($LASTEXITCODE -ne 0) { throw "Cargo failed: $Log" }
}
$manifest=@()
$status=Join-Path $OutputDirectory 'status.txt'
'INCOMPLETE' | Set-Content -LiteralPath $status
Push-Location -LiteralPath $root
try {
    $process.PriorityClass='BelowNormal'
    $env:CARGO_BUILD_JOBS='1'
    $env:RUST_TEST_THREADS='1'
    $env:RUSTFLAGS=''
    $env:CARGO_TARGET_DIR=Join-Path $root 'artifacts\target\quiet-history'
    Write-Output "Artifacts: $OutputDirectory"
    Invoke-Cargo -Arguments @('fmt','--all') -Log 'format.log'
    Write-Output 'Running full default verification and preserved-binary checks.'
    & (Join-Path $PSScriptRoot 'verify.ps1') *> (Join-Path $OutputDirectory 'default-verify.log')
    $control=Join-Path $binaries 'coach-control.exe'
    $lab=Join-Path $binaries 'coach-lab.exe'
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination $control
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach-lab.exe') -Destination $lab
    $manifest += [ordered]@{ id='control'; features=@(); path=$control; sha256=(Get-FileHash $control -Algorithm SHA256).Hash }
    & (Join-Path $PSScriptRoot 'compare-search.ps1') -Reference $preserved -Candidate $control -Lab $lab -Depth 3 -OutputDirectory (Join-Path $OutputDirectory 'default-v-preserved') *> (Join-Path $OutputDirectory 'default-compare.log')
    Invoke-Cargo -Arguments @('build','--release','--locked','--bin','coach','--features','pvs') -Log 'pvs-control-build.log'
    $pvsControl=Join-Path $binaries 'coach-pvs-control.exe'
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination $pvsControl
    $manifest += [ordered]@{ id='pvs-control'; features=@('pvs'); path=$pvsControl; sha256=(Get-FileHash $pvsControl -Algorithm SHA256).Hash }
    & (Join-Path $PSScriptRoot 'compare-search.ps1') -Reference $preservedPvs -Candidate $pvsControl -Lab $lab -Depth 3 -OutputDirectory (Join-Path $OutputDirectory 'pvs-v-preserved') *> (Join-Path $OutputDirectory 'pvs-compare.log')
    $variants=@(
        @{ id='history'; features='quiet-history'; reference=$control },
        @{ id='pvs-history'; features='pvs,quiet-history'; reference=$pvsControl }
    )
    foreach ($variant in $variants) {
        $id=$variant.id
        Write-Output "Full release tests and policy gates for $id."
        Invoke-Cargo -Arguments @('test','--release','--locked','--features',$variant.features,'--','--test-threads=1') -Log "$id-tests.log"
        Invoke-Cargo -Arguments @('clippy','--all-targets','--locked','--features',$variant.features,'--','-D','warnings') -Log "$id-clippy.log"
        Invoke-Cargo -Arguments @('build','--release','--locked','--bin','coach','--features',$variant.features) -Log "$id-build.log"
        $candidate=Join-Path $binaries "coach-$id.exe"
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination $candidate
        $manifest += [ordered]@{ id=$id; features=@($variant.features.Split(',')); path=$candidate; sha256=(Get-FileHash $candidate -Algorithm SHA256).Hash }
        $manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'binaries.json') -Encoding UTF8
        foreach ($depth in @(3,4)) {
            & $lab compare-policy $variant.reference $candidate (Join-Path $OutputDirectory "$id-d$depth") --depth $depth *> (Join-Path $OutputDirectory "$id-d$depth.log")
            if ($LASTEXITCODE -ne 0) { throw "$id failed the policy comparison at depth $depth." }
            $referenceSuite=Join-Path $OutputDirectory "$id-reference-raw-d$depth.tsv"
            $candidateSuite=Join-Path $OutputDirectory "$id-raw-d$depth.tsv"
            & $variant.reference suite $depth > $referenceSuite
            if ($LASTEXITCODE -ne 0) { throw 'Raw control suite failed.' }
            & $candidate suite $depth > $candidateSuite
            if ($LASTEXITCODE -ne 0) { throw 'Raw history suite failed.' }
            $a=@(Import-Csv -LiteralPath $referenceSuite -Delimiter "`t")
            $b=@(Import-Csv -LiteralPath $candidateSuite -Delimiter "`t")
            if ($a.Count -ne 20 -or $b.Count -ne 20 -or @(Compare-Object $a $b -Property id,depth,score).Count) { throw "$id changed raw fixed-depth scores at depth $depth." }
        }
        Invoke-Cargo -Arguments @('build','--locked','--bin','coach','--features',("profile,"+$variant.features)) -Log "$id-profile-build.log"
        $profile=Join-Path $OutputDirectory "$id-profile-d3.tsv"
        & (Join-Path $env:CARGO_TARGET_DIR 'debug\coach.exe') profile 3 > $profile
        if ($LASTEXITCODE -ne 0) { throw 'History diagnostic profile failed.' }
        $a=@(Import-Csv -LiteralPath (Join-Path $OutputDirectory "$id-raw-d3.tsv") -Delimiter "`t")
        $b=@(Import-Csv -LiteralPath $profile -Delimiter "`t")
        if ($b.Count -ne 20 -or @(Compare-Object $a $b -Property id,depth,nodes,score,bestmove,pv).Count) { throw 'Profiling changed the history search.' }
        if (($b | Measure-Object quiet_history_rewards -Sum).Sum -le 0) { throw 'History learning was not exercised.' }
    }
    Invoke-Cargo -Arguments @('test','--locked','--lib','--features','profile,quiet-history,pvs,throughput-experiments,reference-ordering','--','--test-threads=1') -Log 'compatibility-unit.log'
    Invoke-Cargo -Arguments @('clippy','--all-targets','--locked','--features','profile,quiet-history,pvs,throughput-experiments,reference-ordering','--','-D','warnings') -Log 'compatibility-clippy.log'
    [ordered]@{
        recordedUtc=[DateTime]::UtcNow.ToString('o'); timingEligible=$false; idleConfirmedForVerification=$true
        hashMb=32; threads=1; concurrency=1; variants=$manifest
        cargoVersion=(& $cargo --version); rustcVersion=(& (Join-Path (Split-Path -Parent $cargo) 'rustc.exe') --version)
        rustFlags=$env:RUSTFLAGS; releaseProfileOverrides=@(Get-ChildItem Env:CARGO_PROFILE_RELEASE_* | Select-Object Name,Value)
        sourceFiles=@(Get-FileHash -LiteralPath Cargo.toml,src\search.rs,src\history.rs,src\bench.rs -Algorithm SHA256 | Select-Object Path,Hash)
        interpretation='Correctness and node counts only. No timed acceptance, matches or strength claim.'
    } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'manifest.json') -Encoding UTF8
    'PASS: full default/history/PVS-history suites; preserved baselines; 80 policy and raw-score comparisons; profile and compatibility gates. Timing ineligible.' | Set-Content -LiteralPath $status
    Write-Output "PASS; artifacts: $OutputDirectory"
}
catch { ('FAIL: '+$_.Exception.Message) | Set-Content -LiteralPath $status; throw }
finally {
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name,$oldEnvironment[$name],'Process') }
    $process.PriorityClass=$oldPriority
    Pop-Location
}
