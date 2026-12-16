param(
    [Parameter(Mandatory=$true)][ValidateSet('Prepare','Verify')][string]$Mode,
    [Parameter(Mandatory=$true)][string]$ReferenceRoot,
    [string]$OutputDirectory='artifacts\aspiration-cloud'
)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -cne 'true') { throw 'This bounded trial is cloud-only.' }
$root=Split-Path -Parent $PSScriptRoot
$ReferenceRoot=(Resolve-Path -LiteralPath $ReferenceRoot).Path
$OutputDirectory=[IO.Path]::GetFullPath($OutputDirectory)
$tokens=$null; $errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'verify-q-ablation.ps1'),[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw 'Build-helper parse failure.' }
$definitions=@($ast.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -in @('Assert-Child','Source-Inventory') },$true))
if ($definitions.Count -ne 2) { throw 'Build helpers missing/duplicated.' }
. ([scriptblock]::Create(($definitions | ForEach-Object { $_.Extent.Text }) -join [Environment]::NewLine))
Assert-Child $OutputDirectory (Join-Path $root 'artifacts')
Assert-Child ([IO.Path]::GetFullPath($env:CARGO_TARGET_DIR)) (Join-Path $root 'target')
$envNames=@('CARGO_TARGET_DIR','CARGO_BUILD_JOBS','RUST_TEST_THREADS','RUSTFLAGS')
$environment=@{}
foreach ($name in $envNames) { $environment[$name]=[Environment]::GetEnvironmentVariable($name,'Process') }
$env:CARGO_BUILD_JOBS='1'; $env:RUST_TEST_THREADS='1'; $env:RUSTFLAGS=''
$env:CARGO_TARGET_DIR=[IO.Path]::GetFullPath($env:CARGO_TARGET_DIR)
$cargo=(Get-Command cargo -ErrorAction Stop).Source
$binaries=Join-Path $OutputDirectory 'binaries'
$status=Join-Path $OutputDirectory 'status.txt'
$stage=Join-Path $OutputDirectory 'build-source'
$manifestPath=Join-Path $stage 'Cargo.toml'
$inputRecords=@()
$contexts=@(
    @{ name='pvs'; features='q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,pvs,movetime-overhead' },
    @{ name='history'; features='q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,pvs,movetime-overhead,quiet-history' }
)
$aspFields=@('direct_requests','direct_interruptions','narrow_attempts','narrow_interruptions','window_successes','fail_lows','fail_highs','full_researches','research_interruptions','reported_iterations') | ForEach-Object { 'asp_'+$_ }
$fingerprint=@('id','depth','nodes','score','bestmove','pv')
function Invoke-Cargo([string[]]$Arguments,[string]$Log) {
    & $cargo @Arguments *> (Join-Path $OutputDirectory $Log)
    if ($LASTEXITCODE -ne 0) {
        Get-Content -LiteralPath (Join-Path $OutputDirectory $Log) -Tail 500 | ForEach-Object { Write-Host $_ }
        if ($Log -eq 'format.log') {
            & $cargo fmt --manifest-path (Join-Path $root 'Cargo.toml') --all
            if ($LASTEXITCODE -ne 0) { throw 'Diagnostic formatting failed too.' }
            $reports=@()
            foreach ($file in @('src/search.rs','src/fixtures.rs','src/lab.rs','src/bin/coach-lab.rs','src/bench.rs','tests/bench.rs')) {
                $reports+=[ordered]@{ path=('coach3/'+$file); base64=[Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $root $file))) }
            }
            Write-Host ('FORMAT_REPORT_BEGIN'+($reports | ConvertTo-Json -Depth 3 -Compress)+'FORMAT_REPORT_END')
        }
        throw "Cargo failed: $Log"
    }
    if ($Arguments[0] -eq 'test') {
        Select-String -LiteralPath (Join-Path $OutputDirectory $Log) -Pattern '^test result:' | ForEach-Object { Write-Host $_.Line }
    }
}
function Build-Variant([string]$Source,[string]$Features,[string]$Name,[switch]$Tests) {
    $sourceManifest=Join-Path $Source 'Cargo.toml'
    if ($Tests) {
        Invoke-Cargo @('test','--release','--locked','--manifest-path',$sourceManifest,'--features',$Features) "$Name-tests.log"
        Invoke-Cargo @('clippy','--all-targets','--locked','--manifest-path',$sourceManifest,'--features',$Features,'--','-D','warnings') "$Name-clippy.log"
    }
    Assert-Child $stage $OutputDirectory
    if (Test-Path -LiteralPath $stage) {
        if ((Get-Item -LiteralPath $stage).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Build staging cannot be a link.' }
        Remove-Item -LiteralPath $stage -Recurse -Force
    }
    New-Item -ItemType Directory -Path $stage | Out-Null
    foreach ($file in @('Cargo.toml','Cargo.lock','src')) { Copy-Item -LiteralPath (Join-Path $Source $file) -Destination $stage -Recurse }
    $expected=@(Source-Inventory $Source); $actual=@(Source-Inventory $stage)
    if (@(Compare-Object $expected $actual -Property path,sha256).Count) { throw 'Normalized source inventory differs.' }
    $script:inputRecords += [pscustomobject]@{ name=$Name; source=$Source; features=$Features; manifestPath=$manifestPath; files=$actual }
    Invoke-Cargo @('clean','--manifest-path',$manifestPath,'-p','coach-engine') "$Name-clean.log"
    Invoke-Cargo @('build','--release','--locked','--manifest-path',$manifestPath,'--bin','coach','--features',$Features) "$Name-build.log"
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination (Join-Path $binaries "$Name.exe")
}
function Exe([string]$Name) { Join-Path $binaries "$Name.exe" }
function Run-Lab([string]$Command,[string]$Reference,[string]$Candidate,[int]$Depth,[int]$Expected,[string]$Name) {
    $out=Join-Path $OutputDirectory $Name
    $arguments=@($Command,(Exe $Reference),(Exe $Candidate),$out,'--depth',"$Depth")
    if ($Command -like '*walks') { $arguments+=@('--seed','20261215') }
    & (Join-Path $binaries 'coach-lab.exe') @arguments *> "$out.log"
    if ($LASTEXITCODE -ne 0) {
        Get-Content -LiteralPath "$out.log" -Tail 30 | ForEach-Object { Write-Host $_ }
        if (Test-Path -LiteralPath (Join-Path $out 'differences.txt')) { Get-Content -LiteralPath (Join-Path $out 'differences.txt') | ForEach-Object { Write-Host $_ } }
        throw "Comparison failed: $Name"
    }
    $prefix=if ($Command -like 'compare-policy*') { "PASS $Expected policy comparisons;" } else { "PASS $Expected comparisons;" }
    if (-not (Get-Content -LiteralPath (Join-Path $out 'status.txt') -Raw).StartsWith($prefix)) { throw "Unexpected comparison count: $Name" }
}
function Suite([string]$Name,[int]$Depth,[string]$File,[switch]$Profile) {
    $command=if ($Profile) { 'profile' } else { 'suite' }
    & (Exe $Name) $command $Depth > (Join-Path $OutputDirectory $File)
    if ($LASTEXITCODE -ne 0) { throw "Suite failed: $Name" }
    $rows=@(Import-Csv -LiteralPath (Join-Path $OutputDirectory $File) -Delimiter ([char]9))
    if ($rows.Count -ne 20 -or @($rows.id | Select-Object -Unique).Count -ne 20) { throw 'Wrong raw corpus size.' }
    return $rows
}
function Same-Rows($Left,$Right,[string[]]$Properties) {
    if ($Left.Count -ne 20 -or $Right.Count -ne 20 -or @(Compare-Object $Left $Right -Property $Properties).Count) { throw 'Raw corpus mismatch.' }
}
function Assert-Aspiration($Row) {
    foreach ($field in $aspFields) {
        if ([string]$Row.$field -notmatch '^\d+$') { throw "Invalid aspiration counter: $field" }
        [long]::Parse([string]$Row.$field) | Out-Null
    }
    if ([long]$Row.asp_direct_interruptions -gt [long]$Row.asp_direct_requests -or [long]$Row.asp_research_interruptions -gt [long]$Row.asp_full_researches) { throw 'Impossible aspiration interruptions.' }
    if ([long]$Row.asp_narrow_attempts -ne [long]$Row.asp_narrow_interruptions+[long]$Row.asp_window_successes+[long]$Row.asp_fail_lows+[long]$Row.asp_fail_highs) { throw 'Narrow-window partition differs.' }
    if ([long]$Row.asp_full_researches -ne [long]$Row.asp_fail_lows+[long]$Row.asp_fail_highs) { throw 'Full retry partition differs.' }
    $completed=[long]$Row.asp_direct_requests-[long]$Row.asp_direct_interruptions+[long]$Row.asp_window_successes+[long]$Row.asp_full_researches-[long]$Row.asp_research_interruptions
    if ($completed -ne [long]$Row.asp_reported_iterations -or $completed -ne [long]$Row.depth) { throw 'Publication count differs from completed depth.' }
}
function Timing-Total([object[]]$Rounds) {
    if ($Rounds.Count -ne 7) { throw 'Expected one warmup and six measured rounds.' }
    $total=0.0; $measured=0; $warmups=0
    foreach ($round in $Rounds) {
        $value=[double]$round.referenceMs
        if ($value -le 0 -or [double]::IsNaN($value) -or [double]::IsInfinity($value)) { throw 'Invalid total input.' }
        if ($round.excludedWarmup) { $warmups++ } else { $total+=$value; $measured++ }
    }
    if ($measured -ne 6 -or $warmups -ne 1) { throw 'Unexpected warmup/measurement count.' }
    return $total
}
function Median([double[]]$Values) {
    $sorted=@($Values | Sort-Object)
    if (-not $sorted.Count) { throw 'No median samples.' }
    if ($sorted.Count%2) { return $sorted[[int][Math]::Floor($sorted.Count/2)] }
    return ($sorted[$sorted.Count/2-1]+$sorted[$sorted.Count/2])/2
}
# Reuse the already sentinel-tested pure per-position reporter.
$tokens=$null; $errors=$null
$reportAst=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'verify-lazy-ordering.ps1'),[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw 'Reporting helper parse failure.' }
$reporter=@($reportAst.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Position-Summary' },$true))
if ($reporter.Count -ne 1) { throw 'Reporting helper missing/duplicated.' }
. ([scriptblock]::Create($reporter[0].Extent.Text))
$process=[Diagnostics.Process]::GetCurrentProcess()
$priority=$process.PriorityClass
try {
    $process.PriorityClass='BelowNormal'
    if ($Mode -eq 'Prepare') {
        if (Test-Path -LiteralPath $OutputDirectory) { throw 'Fresh policy output required.' }
        New-Item -ItemType Directory -Path $binaries -Force | Out-Null
        'INCOMPLETE: preparing; no policy acceptance yet' | Set-Content -LiteralPath $status
        Invoke-Cargo @('fmt','--manifest-path',(Join-Path $root 'Cargo.toml'),'--all','--','--check') 'format.log'
        Invoke-Cargo @('build','--release','--locked','--manifest-path',(Join-Path $root 'Cargo.toml'),'--bin','coach-lab') 'driver-build.log'
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach-lab.exe') -Destination (Join-Path $binaries 'coach-lab.exe')
        foreach ($context in $contexts) {
            $name=$context.name; $features=$context.features
            Build-Variant $ReferenceRoot $features "$name-pinned"
            Build-Variant $root $features "$name-control"
            Build-Variant $root "$features,aspiration" "$name-candidate" -Tests
            Build-Variant $root "$features,aspiration,profile" "$name-profile" -Tests
        }
        [ordered]@{
            sourceCommit=$env:GITHUB_SHA
            referenceCommit='29ce0297a7016b3366e5dcb956cc400beb59721e'
            defaultFeatures=@()
            normalizedInputs=$inputRecords
            binaries=@(Get-FileHash -LiteralPath (Get-ChildItem -LiteralPath $binaries -Filter '*.exe').FullName -Algorithm SHA256 | Select-Object Path,Hash)
        } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'manifest.json') -Encoding UTF8
        'PREPARED: binaries frozen; remaining source/compatibility/policy/timing gates required' | Set-Content -LiteralPath $status
    } else {
        $manifest=Get-Content -LiteralPath (Join-Path $OutputDirectory 'manifest.json') -Raw | ConvertFrom-Json
        if ($manifest.sourceCommit -cne $env:GITHUB_SHA -or $manifest.defaultFeatures.Count -ne 0 -or $manifest.normalizedInputs.Count -ne 8 -or $manifest.binaries.Count -ne 9) { throw 'Policy manifest mismatch.' }
        foreach ($binary in $manifest.binaries) {
            Assert-Child $binary.Path $binaries
            if ((Get-FileHash -LiteralPath $binary.Path -Algorithm SHA256).Hash -cne $binary.Hash) { throw 'Frozen policy binary changed.' }
        }
        if (-not (Get-Content -LiteralPath (Join-Path $root 'artifacts\throughput-cloud\status.txt') -Raw).StartsWith('PASS: full release gates; 992 exact')) { throw 'Original transparent pipeline did not pass.' }
        $exact=0; $policy=0
        foreach ($context in $contexts) {
            $n=$context.name
            foreach ($depth in @(3,4,5,6)) {
                Run-Lab 'compare' "$n-pinned" "$n-control" $depth 20 "$n-preservation-d$depth"; $exact+=20
            }
            foreach ($depth in @(3,4)) {
                Run-Lab 'compare' "$n-control" "$n-candidate" $depth 20 "$n-inactive-d$depth"; $exact+=20
            }
            Run-Lab 'compare-walks' "$n-control" "$n-candidate" 4 32 "$n-inactive-walk"; $exact+=32
            Run-Lab 'compare-mined' "$n-control" "$n-candidate" 4 10 "$n-inactive-mined"; $exact+=10
            foreach ($depth in @(5,6)) {
                Run-Lab 'compare-policy' "$n-pinned" "$n-candidate" $depth 20 "$n-policy-d$depth"; $policy+=20
                Run-Lab 'compare-policy-mined' "$n-pinned" "$n-candidate" $depth 10 "$n-policy-mined-d$depth"; $policy+=10
            }
            Run-Lab 'compare-policy-walks' "$n-pinned" "$n-candidate" 5 32 "$n-policy-walk"; $policy+=32
        }
        if ($exact -ne 324 -or $policy -ne 184) { throw 'Policy comparison inventory changed.' }
        $raw=@{}; $counts=@()
        foreach ($context in $contexts) {
            $n=$context.name
            foreach ($depth in @(5,6)) {
                $pinned=@(Suite "$n-pinned" $depth "$n-pinned-d$depth.tsv")
                $control=@(Suite "$n-control" $depth "$n-control-d$depth.tsv")
                $candidate=@(Suite "$n-candidate" $depth "$n-candidate-d$depth.tsv")
                $profile=@(Suite "$n-profile" $depth "$n-profile-d$depth.tsv" -Profile)
                Same-Rows $pinned $control $fingerprint
                Same-Rows $pinned $candidate @('id','depth','score')
                Same-Rows $candidate $profile $fingerprint
                foreach ($row in $profile) { Assert-Aspiration $row }
                foreach ($row in @($pinned)+@($control)+@($candidate)) {
                    foreach ($field in $aspFields) {
                        # Pinned pre-instrumentation exporter has no aspiration columns.
                        if ($null -ne $row.PSObject.Properties[$field] -and [string]$row.$field -cne '0') { throw 'Uninstrumented aspiration counter is nonzero.' }
                    }
                }
                $counts+=@($profile | Select-Object (@('id','depth','nodes')+$aspFields))
                if ($depth -eq 6) {
                    $raw["$n-pinned"]=$pinned; $raw["$n-control"]=$control; $raw["$n-candidate"]=$candidate
                }
            }
        }
        $counts | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'aspiration-work.json') -Encoding UTF8
        [ordered]@{
            status='PASS'; sourceCommit=$env:GITHUB_SHA
            transparentChecks=992; additionalExactChecks=$exact; independentPolicyChecks=$policy
            rawScoreChecks=80; profilePlainChecks=80; defaultFeatures=@()
            scope='Deterministic gates only; timing and overall completion remain separate.'
        } | ConvertTo-Json -Depth 3 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'verification.json') -Encoding UTF8
        Get-Content -LiteralPath (Join-Path $OutputDirectory 'verification.json')
        # No cargo/build calls occur below. Six contexts, fixed alternating serial rounds.
        $timing=@()
        foreach ($context in $contexts) {
            $n=$context.name
            foreach ($pair in @(
                @{ name="$n-same-source"; reference="$n-control"; candidate="$n-candidate" },
                @{ name="$n-pinned"; reference="$n-pinned"; candidate="$n-candidate" },
                @{ name="$n-control-preservation"; reference="$n-pinned"; candidate="$n-control" }
            )) {
                $rounds=@(); $samples=@{}
                for ($round=0; $round -lt 7; $round++) {
                    $measured=@{}
                    $roles=if ($round%2) { @('candidate','reference') } else { @('reference','candidate') }
                    foreach ($role in $roles) {
                        $rows=@(Suite $pair[$role] 6 "$($pair.name)-r$round-$role.tsv")
                        Same-Rows $raw[$pair[$role]] $rows $fingerprint
                        $measured[$role]=$rows
                    }
                    $a=0.0; $b=0.0; $short=0
                    for ($i=0; $i -lt 20; $i++) {
                        $left=[double]::Parse($measured.reference[$i].elapsed_ms,[Globalization.CultureInfo]::InvariantCulture)
                        $right=[double]::Parse($measured.candidate[$i].elapsed_ms,[Globalization.CultureInfo]::InvariantCulture)
                        $a+=$left; $b+=$right
                        if ($left -lt 10 -or $right -lt 10) { $short++ }
                        if ($round -gt 0) {
                            $id=$measured.reference[$i].id
                            if (-not $samples.ContainsKey($id)) { $samples[$id]=@() }
                            $samples[$id]+=[pscustomobject]@{ id=$id; referenceMs=$left; candidateMs=$right }
                        }
                    }
                    if ($a -le 0 -or $b -le 0) { throw 'Nonpositive total diagnostic time.' }
                    $rounds+=[ordered]@{ round=$round; excludedWarmup=($round -eq 0); referenceMs=$a; candidateMs=$b; ratio=($a/$b); shortPairs=$short }
                }
                $ratios=@($rounds | Where-Object { -not $_.excludedWarmup } | ForEach-Object { [double]$_.ratio })
                $total=Timing-Total $rounds
                $positions=@(foreach ($id in @($samples.Keys | Sort-Object)) { Position-Summary @($samples[$id]) $total })
                if ($positions.Count -ne 20) { throw 'Position timing inventory changed.' }
                $timing+=[ordered]@{
                    comparison=$pair.name; medianRatio=(Median $ratios)
                    minRatio=($ratios | Measure-Object -Minimum).Minimum
                    maxRatio=($ratios | Measure-Object -Maximum).Maximum
                    candidateFasterRepeats=@($ratios | Where-Object { $_ -gt 1 }).Count
                    rounds=$rounds; perPosition=$positions
                    candidateFasterPositions=@($positions | Where-Object { $null -ne $_.medianRatio -and $_.medianRatio -gt 1 }).Count
                    candidateSlowerPositions=@($positions | Where-Object { $null -ne $_.medianRatio -and $_.medianRatio -lt 1 }).Count
                }
                $timing | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'timing-progress.json') -Encoding UTF8
            }
        }
        [ordered]@{
            recordedUtc=[DateTime]::UtcNow.ToString('o'); sourceCommit=$env:GITHUB_SHA
            exactComparisons=$exact; policyComparisons=$policy; combinedLabChecks=(992+$exact+$policy)
            rawScoreChecks=80; profilePlainChecks=80
            depth=6; measuredRepeats=6; excludedWarmups=1; defaultFeatures=@()
            timingEligible=$false; comparisons=$timing
            interpretation='Shared-host descriptive timings; intentional tree change with independent optimal-root/raw-score verification. Not Elo, hardware acceptance or default promotion.'
        } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'diagnostic-timing.json') -Encoding UTF8
        'PASS: 324 exact + 184 policy checks, 80 raw-score + 80 profile parity; existing 992 transparent checks retained; no match or default promotion' | Set-Content -LiteralPath $status
        Get-Content -LiteralPath (Join-Path $OutputDirectory 'aspiration-work.json')
        Get-Content -LiteralPath (Join-Path $OutputDirectory 'diagnostic-timing.json')
    }
}
catch {
    if (Test-Path -LiteralPath $OutputDirectory) { ('FAIL: '+$_.Exception.Message) | Set-Content -LiteralPath $status }
    throw
}
finally {
    $process.PriorityClass=$priority
    foreach ($name in $envNames) { [Environment]::SetEnvironmentVariable($name,$environment[$name],'Process') }
}
