param(
    [Parameter(Mandatory=$true)][ValidateSet('Prepare','Verify')][string]$Mode,
    [Parameter(Mandatory=$true)][string]$ReferenceRoot,
    [string]$OutputDirectory='artifacts\king-ordering-cloud'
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
    @{ name='base'; features='q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,packed-ordering' },
    @{ name='history'; features='q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,packed-ordering,pvs,quiet-history,movetime-overhead' }
)
$fingerprint=@('id','depth','nodes','score','bestmove','pv')
function Invoke-Cargo([string[]]$Arguments,[string]$Log) {
    & $cargo @Arguments *> (Join-Path $OutputDirectory $Log)
    if ($LASTEXITCODE -ne 0) {
        Get-Content -LiteralPath (Join-Path $OutputDirectory $Log) -Tail 500 | ForEach-Object { Write-Host $_ }
        if ($Log -eq 'format.log') {
            & $cargo fmt --manifest-path (Join-Path $root 'Cargo.toml') --all
            if ($LASTEXITCODE -ne 0) { throw 'Diagnostic formatting failed too.' }
            $reports=@()
            foreach ($file in @('src/search.rs','src/fixtures.rs','src/lab.rs','src/bin/coach-lab.rs','src/main.rs','src/bench.rs','tests/bench.rs')) {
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
$full=Join-Path $root 'artifacts\throughput-cloud'
$binaryRoles=@{
    'base-control'='control'; 'base-pinned'='parent-control'
    'history-control'='history-control'; 'history-pinned'='parent-history-control'
}
function Exe([string]$Name) {
    if ($binaryRoles.ContainsKey($Name)) { return Join-Path $full ('binaries\'+$binaryRoles[$Name]+'.exe') }
    return Join-Path $binaries "$Name.exe"
}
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
function Suite([string]$Name,[int]$Depth,[string]$File,[switch]$Profile,[switch]$King) {
    $command=if ($Profile) { 'profile' } else { 'suite' }
    if ($King) { $command='king-'+$command }
    & (Exe $Name) $command $Depth > (Join-Path $OutputDirectory $File)
    if ($LASTEXITCODE -ne 0) { throw "Suite failed: $Name" }
    $rows=@(Import-Csv -LiteralPath (Join-Path $OutputDirectory $File) -Delimiter ([char]9))
    $count=if ($King) { 10 } else { 20 }
    if ($rows.Count -ne $count -or @($rows.id | Select-Object -Unique).Count -ne $count) { throw 'Wrong raw corpus size.' }
    return $rows
}
function Same-Rows($Left,$Right,[string[]]$Properties) {
    if ($Left.Count -ne $Right.Count -or $Left.Count -notin @(10,20) -or @(Compare-Object $Left $Right -Property $Properties).Count) { throw 'Raw corpus mismatch.' }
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
            Build-Variant $root "$features,king-capture-ordering" "$name-candidate" -Tests
            Build-Variant $root "$features,king-capture-ordering,profile" "$name-profile" -Tests
        }
        [ordered]@{
            sourceCommit=$env:GITHUB_SHA
            referenceCommit='620216d0b14b83e98c08e9fe742ebf6badc3bb13'
            rootSourceInventory=@(Source-Inventory $root)
            defaultFeatures=@()
            normalizedInputs=$inputRecords
            binaries=@(Get-FileHash -LiteralPath (Get-ChildItem -LiteralPath $binaries -Filter '*.exe').FullName -Algorithm SHA256 | Select-Object Path,Hash)
        } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'manifest.json') -Encoding UTF8
        'PREPARED: binaries frozen; remaining source/compatibility/policy/timing gates required' | Set-Content -LiteralPath $status
    } else {
        $manifest=Get-Content -LiteralPath (Join-Path $OutputDirectory 'manifest.json') -Raw | ConvertFrom-Json
        if ($manifest.sourceCommit -cne $env:GITHUB_SHA -or $manifest.defaultFeatures.Count -ne 0 -or $manifest.referenceCommit -cne '620216d0b14b83e98c08e9fe742ebf6badc3bb13' -or $manifest.normalizedInputs.Count -ne 4 -or $manifest.binaries.Count -ne 5) { throw 'Policy manifest mismatch.' }
        foreach ($binary in $manifest.binaries) {
            Assert-Child $binary.Path $binaries
            if ((Get-FileHash -LiteralPath $binary.Path -Algorithm SHA256).Hash -cne $binary.Hash) { throw 'Frozen policy binary changed.' }
        }
        $now=@(Source-Inventory $root)
        if (@(Compare-Object @($manifest.rootSourceInventory) $now -Property path,sha256).Count) { throw 'Source changed after preparation.' }
        if (-not (Get-Content -LiteralPath (Join-Path $full 'status.txt') -Raw).StartsWith('PASS: full release gates; 992 exact')) { throw 'Original transparent pipeline did not pass.' }
        $fullManifest=Get-Content -LiteralPath (Join-Path $full 'manifest.json') -Raw | ConvertFrom-Json
        $mined=Get-Content -LiteralPath (Join-Path $full 'mined-verification.json') -Raw | ConvertFrom-Json
        if ($fullManifest.sourceCommit -cne $env:GITHUB_SHA -or $fullManifest.referenceCommit -cne $manifest.referenceCommit -or
            $fullManifest.defaultFeatures.Count -ne 0 -or $fullManifest.exactComparisons -ne 992 -or
            -not $fullManifest.normalizedBuildPath -or -not $fullManifest.walkValidation -or $fullManifest.walkSeed -ne 20261215 -or
            $fullManifest.experimentalFeature -cne 'tt-compact' -or $mined.status -cne 'PASS' -or $mined.additionalMinedExactChecks -ne 80) { throw 'Full pipeline provenance/counts changed.' }
        foreach ($context in $contexts) {
            $property=if ($context.name -eq 'base') { 'controlFeatures' } else { 'historyControlFeatures' }
            if (($fullManifest.$property -join ',') -cne $context.features) { throw 'Primary control features changed.' }
            $expected=@($context.features,($context.features+',king-capture-ordering'),($context.features+',king-capture-ordering,profile'))
            foreach ($input in @($manifest.normalizedInputs | Where-Object { $_.name -like ($context.name+'-*') })) {
                if ($input.features -cnotin $expected[1..2] -or $input.source -cne $root -or $input.manifestPath -cne $manifestPath) { throw 'Prepared feature/source roles changed.' }
            }
        }
        foreach ($name in $binaryRoles.Keys) {
            $path=Exe $name
            Assert-Child $path (Join-Path $full 'binaries')
            $record=@($fullManifest.binaries | Where-Object { $_.Path -ceq $path })
            if ($record.Count -ne 1 -or (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -cne $record[0].Hash) { throw 'Full pipeline binary role/hash mismatch.' }
        }
        $exact=0; $policy=0
        foreach ($context in $contexts) {
            $n=$context.name
            foreach ($depth in @(3,4,5,6)) {
                Run-Lab 'compare' "$n-pinned" "$n-control" $depth 20 "$n-preservation-d$depth"; $exact+=20
            }
            foreach ($depth in @(4,6)) {
                Run-Lab 'compare-king' "$n-pinned" "$n-control" $depth 10 "$n-king-preservation-d$depth"; $exact+=10
                Run-Lab 'compare-policy' "$n-pinned" "$n-candidate" $depth 20 "$n-policy-d$depth"; $policy+=20
            }
            foreach ($depth in @(5,6)) {
                Run-Lab 'compare-policy-mined' "$n-pinned" "$n-candidate" $depth 10 "$n-policy-mined-d$depth"; $policy+=10
            }
            foreach ($depth in @(3,4,5,6)) {
                Run-Lab 'compare-policy-king' "$n-pinned" "$n-candidate" $depth 10 "$n-policy-king-d$depth"; $policy+=10
            }
            Run-Lab 'compare-policy-walks' "$n-pinned" "$n-candidate" 5 32 "$n-policy-walk"; $policy+=32
        }
        if ($exact -ne 200 -or $policy -ne 264) { throw 'Policy comparison inventory changed.' }
        $raw=@{}; $rawScore=0; $parity=0
        foreach ($context in $contexts) {
            $n=$context.name
            foreach ($depth in @(4,6)) {
                $pinned=@(Suite "$n-pinned" $depth "$n-pinned-d$depth.tsv")
                $control=@(Suite "$n-control" $depth "$n-control-d$depth.tsv")
                $candidate=@(Suite "$n-candidate" $depth "$n-candidate-d$depth.tsv")
                $profile=@(Suite "$n-profile" $depth "$n-profile-d$depth.tsv" -Profile)
                Same-Rows $pinned $control $fingerprint
                Same-Rows $control $candidate @('id','depth','score'); $rawScore+=20
                Same-Rows $candidate $profile $fingerprint; $parity+=20
                if ($depth -eq 6) {
                    $raw["$n-pinned"]=$pinned; $raw["$n-control"]=$control; $raw["$n-candidate"]=$candidate
                }
            }
            foreach ($depth in @(3,4,5,6)) {
                $control=@(Suite "$n-control" $depth "$n-king-control-d$depth.tsv" -King)
                $candidate=@(Suite "$n-candidate" $depth "$n-king-candidate-d$depth.tsv" -King)
                Same-Rows $control $candidate @('id','depth','score'); $rawScore+=10
                if ($depth -in @(4,6)) {
                    $profile=@(Suite "$n-profile" $depth "$n-king-profile-d$depth.tsv" -Profile -King)
                    Same-Rows $candidate $profile $fingerprint; $parity+=10
                }
                if ($depth -eq 6) { $raw["$n-control-king"]=$control; $raw["$n-candidate-king"]=$candidate }
            }
        }
        if ($rawScore -ne 160 -or $parity -ne 120) { throw 'Raw score/profile inventory changed.' }
        [ordered]@{
            status='PASS'; sourceCommit=$env:GITHUB_SHA
            transparentChecks=1072; additionalExactChecks=$exact; independentPolicyChecks=$policy
            rawScoreChecks=$rawScore; profilePlainChecks=$parity; defaultFeatures=@()
            scope='Deterministic gates only; timing and overall completion remain separate.'
        } | ConvertTo-Json -Depth 3 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'verification.json') -Encoding UTF8
        Get-Content -LiteralPath (Join-Path $OutputDirectory 'verification.json')
        # No cargo/build calls occur below. Fixed alternating serial rounds; king corpus is secondary.
        $timing=@()
        foreach ($context in $contexts) {
            $n=$context.name
            foreach ($pair in @(
                @{ name="$n-same-source"; reference="$n-control"; candidate="$n-candidate"; king=$false },
                @{ name="$n-pinned"; reference="$n-pinned"; candidate="$n-candidate"; king=$false },
                @{ name="$n-control-preservation"; reference="$n-pinned"; candidate="$n-control"; king=$false },
                @{ name="$n-king-secondary"; reference="$n-control"; candidate="$n-candidate"; king=$true }
            )) {
                $count=if ($pair.king) { 10 } else { 20 }
                $suffix=if ($pair.king) { '-king' } else { '' }
                $rounds=@(); $samples=@{}
                for ($round=0; $round -lt 7; $round++) {
                    $measured=@{}
                    $roles=if ($round%2) { @('candidate','reference') } else { @('reference','candidate') }
                    foreach ($role in $roles) {
                        $rows=@(Suite $pair[$role] 6 "$($pair.name)-r$round-$role.tsv" -King:$pair.king)
                        Same-Rows $raw[($pair[$role]+$suffix)] $rows $fingerprint
                        $measured[$role]=$rows
                    }
                    $a=0.0; $b=0.0; $short=0
                    for ($i=0; $i -lt $count; $i++) {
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
                if ($positions.Count -ne $count) { throw 'Position timing inventory changed.' }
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
            exactComparisons=$exact; policyComparisons=$policy; combinedLabChecks=(1072+$exact+$policy)
            rawScoreChecks=$rawScore; profilePlainChecks=$parity
            depth=6; measuredRepeats=6; excludedWarmups=1; defaultFeatures=@()
            timingEligible=$false; comparisons=$timing
            interpretation='Shared-host descriptive timings; intentional tree change with independent optimal-root/raw-score verification. Not Elo, hardware acceptance or default promotion.'
        } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'diagnostic-timing.json') -Encoding UTF8
        'PASS: 200 exact + 264 policy checks, 160 raw-score + 120 profile parity; existing 1072 transparent checks retained; no match or default promotion' | Set-Content -LiteralPath $status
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
