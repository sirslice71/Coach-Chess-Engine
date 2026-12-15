param([string]$OutputDirectory)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
if (-not $OutputDirectory) { $OutputDirectory=Join-Path $root ('artifacts\throughput\'+(Get-Date -Format 'yyyyMMdd-HHmmss-fffffff')) }
$OutputDirectory=[IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Throughput verification requires a new output directory.' }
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
$manifest=@()
$status=Join-Path $OutputDirectory 'status.txt'
'INCOMPLETE' | Set-Content -LiteralPath $status
Push-Location -LiteralPath $root
try {
    $process.PriorityClass='BelowNormal'
    $env:CARGO_BUILD_JOBS='1'
    $env:RUST_TEST_THREADS='1'
    $env:RUSTFLAGS=''
    $env:CARGO_TARGET_DIR=Join-Path $root 'artifacts\target\throughput'
    Write-Output "Artifacts: $OutputDirectory"
    Write-Output 'Running full default verification; no games or timing acceptance.'
    & (Join-Path $PSScriptRoot 'verify.ps1') *> (Join-Path $OutputDirectory 'default-verify.log')
    $control=Join-Path $binaries 'coach-control.exe'
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination $control
    $lab=Join-Path $binaries 'coach-lab.exe'
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach-lab.exe') -Destination $lab
    $manifest += [ordered]@{ id='control'; features=@(); path=$control; sha256=(Get-FileHash -LiteralPath $control -Algorithm SHA256).Hash }
    $previous=Join-Path $root 'artifacts\binaries\coach-ordering-candidate.exe'
    if (-not (Test-Path -LiteralPath $previous)) { throw 'Preserved cached-ordering reference is required.' }
    & (Join-Path $PSScriptRoot 'compare-search.ps1') -Reference $previous -Candidate $control -Lab $lab -Depth 3 -OutputDirectory (Join-Path $OutputDirectory 'control-v-preserved') *> (Join-Path $OutputDirectory 'control-compare.log')
    $variants=@('q-tactical-ordering','q-check-eval','eval-tables','throughput-experiments')
    foreach ($feature in $variants) {
        Write-Output "Checking independent variant: $feature"
        Invoke-Cargo -Arguments @('test','--locked','--lib','--features',"profile,$feature",'--','--test-threads=1') -Log "$feature-unit.log"
        Invoke-Cargo -Arguments @('clippy','--all-targets','--locked','--features',$feature,'--','-D','warnings') -Log "$feature-clippy.log"
        Invoke-Cargo -Arguments @('build','--release','--locked','--bin','coach','--features',$feature) -Log "$feature-build.log"
        $candidate=Join-Path $binaries "coach-$feature.exe"
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination $candidate
        $manifest += [ordered]@{ id=$feature; features=@($feature); path=$candidate; sha256=(Get-FileHash -LiteralPath $candidate -Algorithm SHA256).Hash }
        $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'binaries.json') -Encoding UTF8
        & (Join-Path $PSScriptRoot 'compare-search.ps1') -Reference $control -Candidate $candidate -Lab $lab -Depth 3 -OutputDirectory (Join-Path $OutputDirectory "compare-$feature") *> (Join-Path $OutputDirectory "$feature-compare.log")
    }
    Write-Output 'Running full combined release tests and diagnostic operation counts.'
    Invoke-Cargo -Arguments @('test','--release','--locked','--features','throughput-experiments','--','--test-threads=1') -Log 'combined-release-tests.log'
    Invoke-Cargo -Arguments @('build','--locked','--bin','coach','--features','profile,throughput-experiments') -Log 'combined-profile-build.log'
    $profile=Join-Path $OutputDirectory 'combined-profile-d3.tsv'
    & (Join-Path $env:CARGO_TARGET_DIR 'debug\coach.exe') profile 3 > $profile
    if ($LASTEXITCODE -ne 0) { throw 'Diagnostic profile failed.' }
    $reference=Join-Path $root 'artifacts\profile-candidate-d3.tsv'
    $a=@(Import-Csv -LiteralPath $reference -Delimiter "`t")
    $b=@(Import-Csv -LiteralPath $profile -Delimiter "`t")
    $fields=@('id','depth','nodes','score','bestmove','pv','gen_calls','order_calls','generated_moves','qnodes','tt_hits','tt_cutoffs')
    if ($a.Count -ne 20 -or $b.Count -ne 20 -or @(Compare-Object $a $b -Property $fields).Count) { throw 'Profile search fingerprints/non-targeted counters changed.' }
    $summary=[ordered]@{ timingEligible=$false; fingerprint='identical'; baselineProfileSha256=(Get-FileHash $reference -Algorithm SHA256).Hash; combinedProfileSha256=(Get-FileHash $profile -Algorithm SHA256).Hash }
    foreach ($field in @('order_keys','eval_calls')) {
        $old=($a | Measure-Object $field -Sum).Sum
        $new=($b | Measure-Object $field -Sum).Sum
        if ($new -ge $old) { throw "Expected fewer $field operations." }
        $summary[$field]=[ordered]@{ reference=$old; combined=$new; reductionPercent=100*(1-$new/$old) }
    }
    $summary | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'operation-summary.json') -Encoding UTF8
    [ordered]@{
        recordedUtc=[DateTime]::UtcNow.ToString('o'); timingEligible=$false; buildProfile='release, standard Cargo profile; diagnostic counters use debug/profile'
        rustFlags=$env:RUSTFLAGS; releaseProfileOverrides=@(Get-ChildItem Env:CARGO_PROFILE_RELEASE_* | Select-Object Name,Value)
        cargoVersion=(& $cargo --version); rustcVersion=(& (Join-Path (Split-Path -Parent $cargo) 'rustc.exe') --version)
        sourceFiles=@(Get-FileHash -LiteralPath Cargo.toml,src\position.rs,src\search.rs -Algorithm SHA256 | Select-Object Path,Hash)
        variants=$manifest; interpretation='Correctness and operation counts only. No speed or strength acceptance.'
    } | ConvertTo-Json -Depth 7 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'manifest.json') -Encoding UTF8
    'PASS: default and combined release tests; independent feature tests/Clippy; 100 paired search comparisons; counter invariants. Timing ineligible.' | Set-Content -LiteralPath $status
    Write-Output "PASS; artifacts: $OutputDirectory"
}
catch {
    ('FAIL: '+$_.Exception.Message) | Set-Content -LiteralPath $status
    throw
}
finally {
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name,$oldEnvironment[$name],'Process') }
    $process.PriorityClass=$oldPriority
    Pop-Location
}
