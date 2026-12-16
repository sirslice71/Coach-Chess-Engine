param(
    [Parameter(Mandatory=$true)][string]$ReferenceRoot,
    [string]$OutputDirectory,
    [switch]$Cloud,
    [switch]$WalkValidation,
    [switch]$NormalizeBuildPath,
    [ValidateSet('','q-tactical-ordering','q-tactical-ordering,eval-tables','q-tactical-ordering,eval-tables,q-legal-probe','q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter','q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask','q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,packed-ordering')][string]$ControlFeatures = '',
    [switch]$DeferredRepair,
    [ValidateSet('lazy-ordering','lazy-deferred-repair','q-tactical-ordering','q-check-eval','eval-tables','throughput-experiments','q-legal-probe','q-batch-filter','static-eval-cache','q-source-mask','packed-ordering','packed-small-scratch','q-pawn-source','tt-compact')]
    [string]$Experiment = 'lazy-ordering',
    [ValidateRange(3,6)][int]$MeasureDepth = 4,
    [switch]$IdleConfirmed
)
$ErrorActionPreference = 'Stop'
if (-not $Cloud -and -not $IdleConfirmed) { throw 'Use -Cloud on a hosted runner or -IdleConfirmed on an idle local machine.' }
if ($DeferredRepair) {
    if ($Experiment -notin @('lazy-ordering','lazy-deferred-repair')) { throw 'DeferredRepair conflicts with Experiment.' }
    $Experiment = 'lazy-deferred-repair'
}
$DeferredRepair = $Experiment -eq 'lazy-deferred-repair'
if ($NormalizeBuildPath -and (-not $Cloud -or $env:GITHUB_ACTIONS -cne 'true' -or $Experiment -notin @('q-legal-probe','q-batch-filter','static-eval-cache','q-source-mask','packed-ordering','packed-small-scratch','q-pawn-source','tt-compact'))) { throw 'Normalized probe builds require this bounded GitHub cloud experiment.' }
$isHeap = $Experiment -in @('lazy-ordering','lazy-deferred-repair')
$candidateFeature = if ($DeferredRepair) { 'lazy-ordering' } else { $Experiment }
$comparisonDepths = @(@(3,4,$MeasureDepth) | Select-Object -Unique)
$expectedSavings = @(
    switch ($Experiment) {
        'q-tactical-ordering' { @('order_keys') }
        'q-check-eval' { @('eval_calls') }
        'q-legal-probe' { @('buffered_moves') }
        'q-batch-filter' { @('q_filter_checks') }
        'static-eval-cache' { @('eval_computations') }
        'q-source-mask' { @('gen_calls','generated_moves','q_filter_batches') }
        'q-pawn-source' { @('q_source_attack_calls') }
        'packed-small-scratch' { @('scratch_logical_scratch_slots') }
        'throughput-experiments' { @('order_keys','eval_calls') }
        default { @() }
    }
)
$root = Split-Path -Parent $PSScriptRoot
$ReferenceRoot = (Resolve-Path -LiteralPath $ReferenceRoot).Path
if (-not (Test-Path -LiteralPath (Join-Path $ReferenceRoot 'Cargo.toml'))) { throw 'ReferenceRoot must contain the pinned Rust source.' }
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $root ('artifacts\lazy-ordering\' + (Get-Date -Format 'yyyyMMdd-HHmmss-fffffff')) }
$OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
if ($NormalizeBuildPath) {
    $tokens=$null; $errors=$null
    $ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'verify-q-ablation.ps1'),[ref]$tokens,[ref]$errors)
    if ($errors.Count) { throw 'Normalized-build helper parse failure.' }
    $functions=@($ast.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -in @('Assert-Child','Source-Inventory') },$true))
    if ($functions.Count -ne 2) { throw 'Normalized-build helper definitions missing/duplicated.' }
    . ([scriptblock]::Create(($functions | ForEach-Object { $_.Extent.Text }) -join [Environment]::NewLine))
    Assert-Child $OutputDirectory (Join-Path $root 'artifacts')
}
$normalizedInputs=@()
if (Test-Path -LiteralPath $OutputDirectory) { throw 'A new output directory is required.' }
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$binaries = Join-Path $OutputDirectory 'binaries'
New-Item -ItemType Directory -Path $binaries | Out-Null
$status = Join-Path $OutputDirectory 'status.txt'
'INCOMPLETE' | Set-Content -LiteralPath $status
$cargo = Join-Path $HOME '.cargo\bin\cargo.exe'
if (-not (Test-Path -LiteralPath $cargo)) { $cargo = (Get-Command cargo -ErrorAction Stop).Source }
$process = [Diagnostics.Process]::GetCurrentProcess()
$oldPriority = $process.PriorityClass
$environment = @{}
foreach ($name in @('CARGO_TARGET_DIR','CARGO_BUILD_JOBS','RUST_TEST_THREADS','RUSTFLAGS')) { $environment[$name] = [Environment]::GetEnvironmentVariable($name,'Process') }
function Invoke-Cargo([string[]]$Arguments, [string]$Log) {
    & $cargo @Arguments *> (Join-Path $OutputDirectory $Log)
    if ($LASTEXITCODE -ne 0) {
        Get-Content -LiteralPath (Join-Path $OutputDirectory $Log) -Tail 100 | ForEach-Object { Write-Host $_ }
        throw "Cargo failed: $Log"
    }
    if ($Arguments[0] -eq 'test') {
        Select-String -LiteralPath (Join-Path $OutputDirectory $Log) -Pattern '^test result:' | ForEach-Object { Write-Host $_.Line }
    }
}
function Build-Engine([string]$Source, [string]$Features, [string]$Name, [switch]$Tests) {
    $manifest = Join-Path $Source 'Cargo.toml'
    $featureArgs = @()
    if ($Features) { $featureArgs = @('--features',$Features) }
    if ($Tests) {
        Invoke-Cargo -Arguments (@('test','--release','--locked','--manifest-path',$manifest) + $featureArgs) -Log "$Name-tests.log"
        Invoke-Cargo -Arguments (@('clippy','--all-targets','--locked','--manifest-path',$manifest) + $featureArgs + @('--','-D','warnings')) -Log "$Name-clippy.log"
    }
    if ($NormalizeBuildPath) {
        $stage=Join-Path $OutputDirectory 'build-source'
        Assert-Child $stage $OutputDirectory
        Assert-Child $env:CARGO_TARGET_DIR (Join-Path $root 'target')
        if (Test-Path -LiteralPath $stage) {
            if ((Get-Item -LiteralPath $stage).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Build staging cannot be a link.' }
            Remove-Item -LiteralPath $stage -Recurse -Force
        }
        New-Item -ItemType Directory -Path $stage | Out-Null
        foreach ($file in @('Cargo.toml','Cargo.lock','src')) { Copy-Item -LiteralPath (Join-Path $Source $file) -Destination $stage -Recurse }
        $expected=@(Source-Inventory $Source)
        $staged=@(Source-Inventory $stage)
        if (@(Compare-Object $expected $staged -Property path,sha256).Count) { throw 'Normalized source inventory mismatch.' }
        $manifest=Join-Path $stage 'Cargo.toml'
        Invoke-Cargo -Arguments @('clean','--manifest-path',$manifest,'-p','coach-engine') -Log "$Name-clean.log"
        $script:normalizedInputs += [pscustomobject]@{ name=$Name; source=$Source; features=$Features; manifestPath=$manifest; files=$staged }
        Invoke-Cargo -Arguments (@('build','--release','--locked','--manifest-path',$manifest,'--bin','coach') + $featureArgs) -Log "$Name-build.log"
    }
    else {
        Invoke-Cargo -Arguments (@('build','--release','--locked','--manifest-path',$manifest,'--bin','coach','--bin','coach-lab') + $featureArgs) -Log "$Name-build.log"
    }
    $exe = Join-Path $binaries "$Name.exe"
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination $exe
    return $exe
}
function Compare-Exact([string]$Reference, [string]$Candidate, [string]$Name) {
    foreach ($depth in $comparisonDepths) {
        & (Join-Path $PSScriptRoot 'compare-search.ps1') -Reference $Reference -Candidate $Candidate -Lab $lab -Depth $depth -OutputDirectory (Join-Path $OutputDirectory "$Name-d$depth") *> (Join-Path $OutputDirectory "$Name-d$depth.log")
    }
}
function Suite([string]$Exe, [string]$Path, [switch]$Profile) {
    $mode = if ($Profile) { 'profile' } else { 'suite' }
    & $Exe $mode $MeasureDepth > $Path
    if ($LASTEXITCODE -ne 0) { throw "Suite failed: $Path" }
    $rows = @(Import-Csv -LiteralPath $Path -Delimiter ([char]9))
    if ($rows.Count -ne 20) { throw "Wrong corpus size: $Path" }
    return $rows
}
function Same-Rows($Left, $Right, [string[]]$Properties) {
    if ($Left.Count -ne 20 -or $Right.Count -ne 20 -or @(Compare-Object $Left $Right -Property $Properties).Count) { throw 'Corpus fingerprints/counters differ.' }
}
function Median([double[]]$Values) {
    $sorted = @($Values | Sort-Object)
    if ($sorted.Count % 2) { return $sorted[[int][Math]::Floor($sorted.Count / 2)] }
    return ($sorted[$sorted.Count / 2 - 1] + $sorted[$sorted.Count / 2]) / 2
}

function Feature-Context([string]$ControlFeatures, [string]$CandidateFeature) {
    if ($ControlFeatures -notin @('','q-tactical-ordering','q-tactical-ordering,eval-tables','q-tactical-ordering,eval-tables,q-legal-probe','q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter','q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask','q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,packed-ordering')) { throw 'Unsupported control feature context.' }
    if ($ControlFeatures -and $CandidateFeature -notin @('eval-tables','q-check-eval','q-legal-probe','q-batch-filter','static-eval-cache','q-source-mask','packed-ordering','packed-small-scratch','q-pawn-source','tt-compact')) { throw 'Unsupported single-treatment feature context.' }
    if ($ControlFeatures -eq 'q-tactical-ordering,eval-tables' -and $CandidateFeature -notin @('q-check-eval','q-legal-probe')) { throw 'Filter/table control permits only isolated check-eval or legal-probe treatments.' }
    if ($CandidateFeature -eq 'q-legal-probe' -and $ControlFeatures -ne 'q-tactical-ordering,eval-tables') { throw 'Legal-probe experiment requires the verified filter/table control.' }
    if ($ControlFeatures -eq 'q-tactical-ordering,eval-tables,q-legal-probe' -and $CandidateFeature -ne 'q-batch-filter') { throw 'Probe control permits only the isolated batch-filter treatment.' }
    if ($CandidateFeature -eq 'q-batch-filter' -and $ControlFeatures -ne 'q-tactical-ordering,eval-tables,q-legal-probe') { throw 'Batch-filter experiment requires the verified filter/table/probe control.' }
    if ($ControlFeatures -eq 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter' -and $CandidateFeature -notin @('static-eval-cache','q-source-mask')) { throw 'Batch control permits only isolated cache or source-mask treatments.' }
    if ($CandidateFeature -eq 'static-eval-cache' -and $ControlFeatures -ne 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter') { throw 'Static-eval-cache experiment requires its verified batch control.' }
    if ($CandidateFeature -eq 'q-source-mask' -and $ControlFeatures -ne 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter') { throw 'Source-mask experiment requires the verified cache-OFF batch control.' }
    if ($ControlFeatures -eq 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask' -and $CandidateFeature -ne 'packed-ordering') { throw 'Source-mask control permits only isolated packed ordering.' }
    if ($CandidateFeature -eq 'packed-ordering' -and $ControlFeatures -ne 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask') { throw 'Packed ordering requires the verified source-mask control.' }
    if ($ControlFeatures -eq 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,packed-ordering' -and $CandidateFeature -notin @('packed-small-scratch','q-pawn-source','tt-compact')) { throw 'Packed control permits only an isolated scratch, pawn-source or TT storage treatment.' }
    if ($CandidateFeature -eq 'packed-small-scratch' -and $ControlFeatures -ne 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,packed-ordering') { throw 'Short scratch requires the verified packed control.' }
    if ($CandidateFeature -eq 'q-pawn-source' -and $ControlFeatures -ne 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,packed-ordering') { throw 'Pawn source batching requires the verified full packed control.' }
    if ($CandidateFeature -eq 'tt-compact' -and $ControlFeatures -ne 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,packed-ordering') { throw 'Compact TT requires the verified full packed control.' }
    $control = $ControlFeatures
    $historyControl = (@($control,'pvs,quiet-history,movetime-overhead') | Where-Object { $_ }) -join ','
    $candidate = (@($control,$CandidateFeature) | Where-Object { $_ }) -join ','
    $historyCandidate = (@($historyControl,$CandidateFeature) | Where-Object { $_ }) -join ','
    [pscustomobject]@{
        control=$control; historyControl=$historyControl
        candidate=$candidate; historyCandidate=$historyCandidate
    }
}

function Assert-EvaluationRow($Row,[bool]$Cached) {
    foreach ($field in @('eval_calls','eval_computations','eval_cache_hits','eval_cache_misses','eval_cache_bytes')) {
        if ([string]$Row.$field -notmatch '^\d+$') { throw "Invalid evaluation field: $field" }
        [long]::Parse([string]$Row.$field) | Out-Null
    }
    if ([long]$Row.eval_computations + [long]$Row.eval_cache_hits -ne [long]$Row.eval_calls) { throw 'Evaluation request partition mismatch.' }
    if ($Cached) {
        if ([long]$Row.eval_cache_misses -ne [long]$Row.eval_computations -or [long]$Row.eval_cache_bytes -le 0 -or [long]$Row.eval_cache_bytes -gt 1048576) { throw 'Invalid cache computation/memory accounting.' }
    } elseif ([long]$Row.eval_cache_hits -ne 0 -or [long]$Row.eval_cache_misses -ne 0 -or [long]$Row.eval_cache_bytes -ne 0) {
        throw 'Disabled evaluation cache recorded activity or memory.'
    }
}

function Assert-ScratchRow($Row,[bool]$Packed,[bool]$Small) {
    $fields=@('scratch_sorts','scratch_small_sorts','scratch_large_sorts','scratch_moves','scratch_small_moves','scratch_large_moves','scratch_logical_scratch_slots')
    foreach ($field in $fields) {
        if ([string]$Row.$field -notmatch '^\d+$') { throw "Invalid scratch counter: $field" }
        [long]::Parse([string]$Row.$field) | Out-Null
    }
    if (-not $Packed) {
        foreach ($field in $fields) { if ([long]$Row.$field -ne 0) { throw 'Disabled packed ordering recorded scratch activity.' } }
        return
    }
    if ([long]$Row.scratch_sorts -ne [long]$Row.scratch_small_sorts+[long]$Row.scratch_large_sorts) { throw 'Scratch sort partition differs.' }
    if ([long]$Row.scratch_moves -ne [long]$Row.scratch_small_moves+[long]$Row.scratch_large_moves) { throw 'Scratch move partition differs.' }
    if ([long]$Row.scratch_logical_scratch_slots -ne 16L*[long]$Row.scratch_small_sorts+256L*[long]$Row.scratch_large_sorts) { throw 'Logical scratch slot partition differs.' }
    if ([long]$Row.scratch_sorts -gt [long]$Row.order_calls -or [long]$Row.scratch_moves -ne [long]$Row.order_keys) { throw 'Scratch sort/key counts differ from actual eager ordering.' }
    if (-not $Small -and ([long]$Row.scratch_small_sorts -ne 0 -or [long]$Row.scratch_small_moves -ne 0)) { throw 'Full packed control entered the short route.' }
    if ([long]$Row.scratch_small_moves -lt 2L*[long]$Row.scratch_small_sorts -or [long]$Row.scratch_small_moves -gt 16L*[long]$Row.scratch_small_sorts) { throw 'Short route move range differs.' }
    $minimum=if ($Small) { 17L } else { 2L }
    if ([long]$Row.scratch_large_moves -lt $minimum*[long]$Row.scratch_large_sorts -or [long]$Row.scratch_large_moves -gt 256L*[long]$Row.scratch_large_sorts) { throw 'Full route move range differs.' }
}

function Assert-TtLayoutRows($Before,$After) {
    if ($Before.Count -ne 20 -or $After.Count -ne 20) { throw 'TT layout corpus size mismatch.' }
    foreach ($rows in @($Before,$After)) {
        foreach ($row in $rows) {
            foreach ($field in @('tt_entries','tt_entry_bytes','tt_reference_entry_bytes','tt_table_bytes')) {
                if ([string]$row.$field -notmatch '^\d+$') { throw "Invalid TT memory field: $field" }
                [long]::Parse([string]$row.$field) | Out-Null
            }
            if ([long]$row.tt_entries -le 0 -or ([long]$row.tt_entries -band ([long]$row.tt_entries-1)) -ne 0) { throw 'TT count is not a positive power of two.' }
            if ([long]$row.tt_table_bytes -ne [long]$row.tt_entries*[long]$row.tt_entry_bytes) { throw 'TT backing capacity differs from reported entry count.' }
        }
    }
    $a=$Before[0]; $b=$After[0]
    foreach ($row in $Before) {
        foreach ($field in @('tt_entries','tt_entry_bytes','tt_reference_entry_bytes','tt_table_bytes')) {
            if ($row.$field -cne $a.$field) { throw 'Control table memory changed between fixtures.' }
        }
    }
    foreach ($row in $After) {
        foreach ($field in @('tt_entries','tt_entry_bytes','tt_reference_entry_bytes','tt_table_bytes')) {
            if ($row.$field -cne $b.$field) { throw 'Candidate table memory changed between fixtures.' }
        }
    }
    if ([long]$a.tt_entries -ne [long]$b.tt_entries -or [long]$a.tt_entries -ne 1048576) { throw 'Hash32 entry count/index policy changed.' }
    if ([long]$a.tt_entry_bytes -ne 24 -or [long]$a.tt_reference_entry_bytes -ne 24 -or [long]$b.tt_reference_entry_bytes -ne 24 -or [long]$b.tt_entry_bytes -ne 16) { throw 'Unexpected pinned x64 TT layout.' }
    [ordered]@{
        entries=[long]$a.tt_entries; controlEntryBytes=[long]$a.tt_entry_bytes
        candidateEntryBytes=[long]$b.tt_entry_bytes
        controlTableBytes=[long]$a.tt_table_bytes; candidateTableBytes=[long]$b.tt_table_bytes
        reductionPercent=(100.0*([long]$a.tt_table_bytes-[long]$b.tt_table_bytes)/[long]$a.tt_table_bytes)
        interpretation='Per-engine backing buffer footprint, not 20 simultaneous tables, extra entries, allocator overhead or CPU/Elo proof.'
    }
}

function Assert-PawnRows($Before,$After) {
    if (-not $Before.Count -or $Before.Count -ne $After.Count) { throw 'Pawn accounting corpus mismatch.' }
    $totals=[ordered]@{ referenceAttackCalls=0L; candidateAttackCalls=0L; bulkMaps=0L; batchedOrigins=0L }
    for ($i=0; $i -lt $Before.Count; $i++) {
        $a=$Before[$i]; $b=$After[$i]
        foreach ($row in @($a,$b)) {
            foreach ($field in @('q_source_masks','q_source_attack_calls','q_pawn_maps','q_pawn_origins')) {
                if ([string]$row.$field -notmatch '^\d+$') { throw "Invalid pawn counter: $field" }
                [long]::Parse([string]$row.$field) | Out-Null
            }
        }
        if ([long]$a.q_pawn_maps -ne 0 -or [long]$a.q_pawn_origins -ne 0) { throw 'Pawn control recorded bulk activity.' }
        if ([long]$a.q_source_masks -ne [long]$b.q_source_masks) { throw 'Source scan count changed.' }
        if ([long]$a.q_source_attack_calls-[long]$b.q_source_attack_calls -ne [long]$b.q_pawn_origins) { throw 'Saved attack API calls differ from covered pawn origins.' }
        if ([long]$b.q_pawn_maps -gt [long]$b.q_source_masks -or [long]$b.q_pawn_maps -gt [long]$b.q_pawn_origins -or [long]$b.q_pawn_origins -gt 64L*[long]$b.q_pawn_maps) { throw 'Bulk map/origin partition impossible.' }
        $totals.referenceAttackCalls += [long]$a.q_source_attack_calls
        $totals.candidateAttackCalls += [long]$b.q_source_attack_calls
        $totals.bulkMaps += [long]$b.q_pawn_maps
        $totals.batchedOrigins += [long]$b.q_pawn_origins
    }
    if ($totals.bulkMaps -le 0 -or $totals.batchedOrigins -le 0) { throw 'Bulk pawn maps not exercised.' }
    $totals['interpretation']='Actual saved attack API calls plus explicit bulk mask/origin work; not zero CPU cost, hardware writes or Elo.'
    return $totals
}

function Assert-SourceRows($Before,$After) {
    if ($Before.Count -eq 0 -or $Before.Count -ne $After.Count) { throw 'Source accounting row count mismatch.' }
    $totals = [ordered]@{ sourceMasks=0L; attackCalls=0L; candidateSourceBits=0L; emptyGeneratorExits=0L; referenceGenCalls=0L; candidateGenCalls=0L; referenceCallbackMoves=0L; candidateCallbackMoves=0L; referenceBatches=0L; candidateBatches=0L }
    for ($i=0; $i -lt $Before.Count; $i++) {
        $a=$Before[$i]; $b=$After[$i]
        foreach ($row in @($a,$b)) {
            foreach ($field in @('qnodes','gen_calls','generated_moves','q_filter_batches','q_source_masks','q_source_attack_calls','q_source_candidates','q_source_empty')) {
                if ([string]$row.$field -notmatch '^\d+$') { throw "Invalid source field: $field" }
                [long]::Parse([string]$row.$field) | Out-Null
            }
        }
        foreach ($field in @('q_source_masks','q_source_attack_calls','q_source_candidates','q_source_empty')) {
            if ([long]$a.$field -ne 0) { throw 'Source-mask control recorded feature activity.' }
        }
        if ([long]$a.gen_calls - [long]$b.gen_calls -ne [long]$b.q_source_empty) { throw 'Legal-generator skip count mismatch.' }
        if ([long]$b.q_source_empty -gt [long]$b.q_source_masks -or [long]$b.q_source_masks -gt [long]$b.qnodes) { throw 'Source-mask/empty/qnode count mismatch.' }
        foreach ($field in @('gen_calls','generated_moves','q_filter_batches')) {
            if ([long]$b.$field -gt [long]$a.$field) { throw "Source candidate increased $field." }
        }
        $totals.sourceMasks += [long]$b.q_source_masks
        $totals.attackCalls += [long]$b.q_source_attack_calls
        $totals.candidateSourceBits += [long]$b.q_source_candidates
        $totals.emptyGeneratorExits += [long]$b.q_source_empty
        $totals.referenceGenCalls += [long]$a.gen_calls
        $totals.candidateGenCalls += [long]$b.gen_calls
        $totals.referenceCallbackMoves += [long]$a.generated_moves
        $totals.candidateCallbackMoves += [long]$b.generated_moves
        $totals.referenceBatches += [long]$a.q_filter_batches
        $totals.candidateBatches += [long]$b.q_filter_batches
    }
    if ($totals.sourceMasks -le 0 -or $totals.attackCalls -le 0 -or $totals.candidateSourceBits -le 0 -or $totals.emptyGeneratorExits -le 0) { throw 'Source experiment did not exercise masks, attacks, tactical sources and empty exits.' }
    $totals['interpretation']='Actual legal-generator API/callback inventory savings plus explicit extra geometric-attack work; not fewer legal choices, CPU savings or Elo proof.'
    return $totals
}

function Position-Summary([object[]]$Samples, [double]$ReferenceTotal) {
    if ($Samples.Count -ne 6 -or $ReferenceTotal -le 0 -or [double]::IsNaN($ReferenceTotal) -or [double]::IsInfinity($ReferenceTotal)) { throw "Invalid diagnostic position sample count/total: samples=$($Samples.Count), referenceTotal=$ReferenceTotal." }
    if (@($Samples.id | Select-Object -Unique).Count -ne 1) { throw 'Mixed diagnostic fixture IDs.' }
    foreach ($sample in $Samples) {
        foreach ($value in @([double]$sample.referenceMs,[double]$sample.candidateMs)) {
            if ($value -lt 0 -or [double]::IsNaN($value) -or [double]::IsInfinity($value)) { throw 'Invalid diagnostic position time.' }
        }
    }
    $ratios = @($Samples | Where-Object { $_.candidateMs -gt 0 } | ForEach-Object { $_.referenceMs / $_.candidateMs })
    [pscustomobject][ordered]@{
        id=$Samples[0].id
        measuredPairs=$Samples.Count
        validRatios=$ratios.Count
        medianReferenceMs=(Median @($Samples.referenceMs))
        medianCandidateMs=(Median @($Samples.candidateMs))
        medianRatio=$(if ($ratios.Count) { Median $ratios } else { $null })
        minRatio=$(if ($ratios.Count) { ($ratios | Measure-Object -Minimum).Minimum } else { $null })
        maxRatio=$(if ($ratios.Count) { ($ratios | Measure-Object -Maximum).Maximum } else { $null })
        candidateFasterRepeats=@($Samples | Where-Object { $_.referenceMs -gt $_.candidateMs }).Count
        shortPairs=@($Samples | Where-Object { $_.referenceMs -lt 10 -or $_.candidateMs -lt 10 }).Count
        referenceTimeSharePercent=(100 * ($Samples | Measure-Object referenceMs -Sum).Sum / $ReferenceTotal)
        interpretation='Descriptive only. Rounded-zero candidate samples have no ratio; short cases are noisy.'
    }
}
# Pure reporting sentinels: this does not run an engine or enter measured timing.
$summaryFixture = @([pscustomobject]@{ id='synthetic'; referenceMs=20.0; candidateMs=10.0 }) * 6
$summaryCheck = Position-Summary $summaryFixture 120.0
if ($summaryCheck.medianRatio -ne 2 -or $summaryCheck.referenceTimeSharePercent -ne 100 -or $summaryCheck.shortPairs -ne 0) { throw 'Diagnostic summary arithmetic sentinel failed.' }
$zeroFixture = @([pscustomobject]@{ id='synthetic'; referenceMs=0.0; candidateMs=0.0 }) * 6
$zeroCheck = Position-Summary $zeroFixture 120.0
if ($zeroCheck.validRatios -ne 0 -or $null -ne $zeroCheck.medianRatio -or $zeroCheck.shortPairs -ne 6) { throw 'Diagnostic summary zero-time sentinel failed.' }
$rejectedShortSample = $false
try { Position-Summary @($summaryFixture | Select-Object -First 5) 120.0 | Out-Null }
catch { $rejectedShortSample = $true }
if (-not $rejectedShortSample) { throw 'Diagnostic summary incomplete-sample sentinel failed.' }

Push-Location -LiteralPath $root
try {
    $process.PriorityClass = 'BelowNormal'
    $env:CARGO_BUILD_JOBS = '1'
    $env:RUST_TEST_THREADS = '1'
    $env:RUSTFLAGS = ''
    if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $root 'target\lazy-ordering' }
    $env:CARGO_TARGET_DIR = [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR)
    Write-Output "Artifacts: $OutputDirectory"
    if ($NormalizeBuildPath) {
        Assert-Child $env:CARGO_TARGET_DIR (Join-Path $root 'target')
        Invoke-Cargo -Arguments @('build','--release','--locked','--manifest-path',(Join-Path $root 'Cargo.toml'),'--bin','coach-lab') -Log 'driver-build.log'
        $lab=Join-Path $binaries 'coach-lab.exe'
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach-lab.exe') -Destination $lab
    }
    $features = Feature-Context -ControlFeatures $ControlFeatures -CandidateFeature $candidateFeature
    $control = Build-Engine -Source $root -Features $features.control -Name 'control' -Tests
    if (-not $NormalizeBuildPath) {
        $lab = Join-Path $binaries 'coach-lab.exe'
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach-lab.exe') -Destination $lab
    }
    $historyControl = Build-Engine -Source $root -Features $features.historyControl -Name 'history-control' -Tests
    $candidate = Build-Engine -Source $root -Features $features.candidate -Name 'candidate' -Tests
    $historyCandidate = Build-Engine -Source $root -Features $features.historyCandidate -Name 'history-candidate' -Tests
    $oldControl = Build-Engine -Source $ReferenceRoot -Features $features.control -Name 'parent-control'
    $oldHistoryControl = Build-Engine -Source $ReferenceRoot -Features $features.historyControl -Name 'parent-history-control'
    Compare-Exact $oldControl $control 'control-preservation'
    Compare-Exact $oldHistoryControl $historyControl 'history-control-preservation'
    Compare-Exact $control $candidate 'candidate-preservation'
    Compare-Exact $historyControl $historyCandidate 'history-candidate-preservation'
    $exactComparisons = 4 * 20 * $comparisonDepths.Count
    if ($DeferredRepair) {
        $deferred = Build-Engine -Source $root -Features 'lazy-deferred-repair' -Name 'deferred' -Tests
        $historyDeferred = Build-Engine -Source $root -Features 'pvs,quiet-history,movetime-overhead,lazy-deferred-repair' -Name 'history-deferred' -Tests
        $oldLazy = Build-Engine -Source $ReferenceRoot -Features 'lazy-ordering' -Name 'parent-lazy'
        $oldHistoryLazy = Build-Engine -Source $ReferenceRoot -Features 'pvs,quiet-history,movetime-overhead,lazy-ordering' -Name 'parent-history-lazy'
        Compare-Exact $oldLazy $candidate 'parent-lazy-preservation'
        Compare-Exact $oldHistoryLazy $historyCandidate 'parent-history-lazy-preservation'
        Compare-Exact $candidate $deferred 'deferred-preservation'
        Compare-Exact $historyCandidate $historyDeferred 'history-deferred-preservation'
        $exactComparisons += 4 * 20 * $comparisonDepths.Count
    }
    if ($Experiment -in @('q-legal-probe','q-batch-filter','static-eval-cache','q-source-mask','packed-ordering','packed-small-scratch','q-pawn-source','tt-compact')) {
        $ordinary = Build-Engine -Source $root -Features '' -Name 'ordinary'
        $ordinaryHistory = Build-Engine -Source $root -Features 'pvs,quiet-history,movetime-overhead' -Name 'ordinary-history'
        $oldOrdinary = Build-Engine -Source $ReferenceRoot -Features '' -Name 'pinned-ordinary'
        $oldOrdinaryHistory = Build-Engine -Source $ReferenceRoot -Features 'pvs,quiet-history,movetime-overhead' -Name 'pinned-ordinary-history'
        Compare-Exact $oldOrdinary $ordinary 'ordinary-default-preservation'
        Compare-Exact $oldOrdinaryHistory $ordinaryHistory 'ordinary-history-preservation'
        $exactComparisons += 2 * 20 * $comparisonDepths.Count
        if ($NormalizeBuildPath) {
            $repeatOrdinary = Build-Engine -Source $root -Features '' -Name 'repeat-ordinary'
            $repeatOrdinaryHistory = Build-Engine -Source $root -Features 'pvs,quiet-history,movetime-overhead' -Name 'repeat-ordinary-history'
            Compare-Exact $ordinary $repeatOrdinary 'aa-ordinary'
            Compare-Exact $ordinaryHistory $repeatOrdinaryHistory 'aa-ordinary-history'
            $exactComparisons += 2 * 20 * $comparisonDepths.Count
        }
    }
    if ($WalkValidation) {
        $walkPairs = @(
            @{ reference=$oldControl; candidate=$control; name='walk-control-preservation' },
            @{ reference=$oldHistoryControl; candidate=$historyControl; name='walk-history-control-preservation' },
            @{ reference=$control; candidate=$candidate; name='walk-candidate-preservation' },
            @{ reference=$historyControl; candidate=$historyCandidate; name='walk-history-candidate-preservation' }
        )
        if ($Experiment -in @('q-legal-probe','q-batch-filter','static-eval-cache','q-source-mask','packed-ordering','packed-small-scratch','q-pawn-source','tt-compact')) {
            $walkPairs += @(
                @{ reference=$oldOrdinary; candidate=$ordinary; name='walk-ordinary-default' },
                @{ reference=$oldOrdinaryHistory; candidate=$ordinaryHistory; name='walk-ordinary-history' }
            )
        }
        if ($NormalizeBuildPath) {
            $walkPairs += @(
                @{ reference=$ordinary; candidate=$repeatOrdinary; name='walk-aa-ordinary' },
                @{ reference=$ordinaryHistory; candidate=$repeatOrdinaryHistory; name='walk-aa-ordinary-history' }
            )
        }
        foreach ($pair in $walkPairs) {
            foreach ($depth in @(4,5)) {
                $directory = Join-Path $OutputDirectory "$($pair.name)-d$depth"
                & $lab compare-walks $pair.reference $pair.candidate $directory --depth $depth --seed 20261215 *> "$directory.log"
                if ($LASTEXITCODE -ne 0) { throw "Walk comparison failed: $directory" }
                $exactComparisons += 32
            }
        }
    }
    if ($NormalizeBuildPath -and $WalkValidation -and $MeasureDepth -eq 5 -and $exactComparisons -ne 992) { throw 'Normalized comparison count changed.' }
    Write-Output "$exactComparisons exact depth/node/score/bestmove/PV comparisons PASS."
    $fingerprint = @('id','depth','nodes','score','bestmove','pv')
    $aspirationFields=@('asp_direct_requests','asp_direct_interruptions','asp_narrow_attempts','asp_narrow_interruptions','asp_window_successes','asp_fail_lows','asp_fail_highs','asp_full_researches','asp_research_interruptions','asp_reported_iterations')
    $counterFields = $fingerprint + @('gen_calls','eval_calls','order_calls','order_keys','generated_moves','qnodes','tt_hits','tt_cutoffs','pvs_scouts','pvs_researches','pvs_root_scouts','pvs_root_researches','quiet_history_rewards','quiet_history_penalties','buffered_moves','q_legal_probes')
    $scratchFields=@('scratch_sorts','scratch_small_sorts','scratch_large_sorts','scratch_moves','scratch_small_moves','scratch_large_moves','scratch_logical_scratch_slots')
    $counterFields += @('ttord_main_sorts','ttord_main_moves','ttord_tt_first_eligible','ttord_tt_first_cutoffs','ttord_tt_first_tail_keys','ttord_root_eligible','ttord_root_cutoffs','ttord_root_tail_keys','ttord_null_eligible','ttord_null_cutoffs')
    $counterFields += @('tt_entries','tt_entry_bytes','tt_reference_entry_bytes','tt_table_bytes')
    $counterFields += @('q_pawn_maps','q_pawn_origins')
    $counterFields += $scratchFields
    $counterFields += $aspirationFields
    $counterFields += @('q_source_masks','q_source_attack_calls','q_source_candidates','q_source_empty')
    $counterFields += @('eval_computations','eval_cache_hits','eval_cache_misses')
    $counterFields += @('q_filter_checks','q_filter_batches')
    $counterFields += @('ttp_probes','ttp_empty','ttp_collisions','ttp_root_hits','ttp_depth_rejected','ttp_exact_cutoffs','ttp_lower_cutoffs','ttp_upper_cutoffs','ttp_bound_rejected','ttp_stores','ttp_empty_stores','ttp_same_key_stores','ttp_collision_stores')
    $allowedCounterChanges = @($expectedSavings)
    if ($Experiment -eq 'tt-compact') { $allowedCounterChanges += @('tt_entry_bytes','tt_table_bytes') }
    if ($Experiment -eq 'q-pawn-source') { $allowedCounterChanges += @('q_pawn_maps','q_pawn_origins') }
    if ($Experiment -eq 'packed-small-scratch') { $allowedCounterChanges += @('scratch_small_sorts','scratch_large_sorts','scratch_small_moves','scratch_large_moves') }
    if ($Experiment -eq 'packed-ordering') { $allowedCounterChanges += $scratchFields }
    if ($Experiment -eq 'q-source-mask') { $allowedCounterChanges += @('q_source_masks','q_source_attack_calls','q_source_candidates','q_source_empty') }
    if ($Experiment -eq 'static-eval-cache') { $allowedCounterChanges += @('eval_cache_hits','eval_cache_misses') }
    if ($Experiment -eq 'q-legal-probe') {
        $allowedCounterChanges += @('gen_calls','generated_moves','q_legal_probes')
    }
    if ($allowedCounterChanges.Count -gt 0) {
        $counterFields = @($counterFields | Where-Object { $_ -notin $allowedCounterChanges })
    }
    if (-not $isHeap) {
        $counterFields += @('lazy_ordering_nodes','lazy_ordering_picks','lazy_ordering_comparisons','lazy_unselected_moves')
    }
    $variants = @(
        @{ name='control'; features=("profile," + $features.control).TrimEnd(','); exe=$control },
        @{ name='candidate'; features="profile,$($features.candidate)"; exe=$candidate },
        @{ name='history-control'; features="profile,$($features.historyControl)"; exe=$historyControl },
        @{ name='history-candidate'; features="profile,$($features.historyCandidate)"; exe=$historyCandidate }
    )
    if ($DeferredRepair) {
        $variants += @(
            @{ name='deferred'; features='profile,lazy-deferred-repair'; exe=$deferred },
            @{ name='history-deferred'; features='profile,pvs,quiet-history,movetime-overhead,lazy-deferred-repair'; exe=$historyDeferred }
        )
    }
    $plainRows = @{}
    $profileRows = @{}
    foreach ($variant in $variants) {
        $name = $variant.name
        $plainRows[$name] = @(Suite -Exe $variant.exe -Path (Join-Path $OutputDirectory "$name-raw.tsv"))
        $profileExe = Build-Engine -Source $root -Features $variant.features -Name "$name-profile"
        $profileRows[$name] = @(Suite -Exe $profileExe -Path (Join-Path $OutputDirectory "$name-profile.tsv") -Profile)
        Same-Rows $plainRows[$name] $profileRows[$name] $fingerprint
        $cached = @($variant.features -split ',') -contains 'static-eval-cache'
        foreach ($row in $profileRows[$name]) {
            Assert-EvaluationRow $row $cached
            Assert-ScratchRow $row (@($variant.features -split ',') -contains 'packed-ordering') (@($variant.features -split ',') -contains 'packed-small-scratch')
            foreach ($field in $aspirationFields) {
                if ([string]$row.$field -cne '0') { throw 'Transparent pipeline unexpectedly enabled aspiration.' }
            }
        }
    }
    if ($Experiment -in @('q-legal-probe','q-batch-filter','static-eval-cache','q-source-mask','packed-ordering','packed-small-scratch','q-pawn-source','tt-compact')) {
        $plainRows['ordinary'] = @(Suite -Exe $ordinary -Path (Join-Path $OutputDirectory 'ordinary-raw.tsv'))
        $plainRows['ordinary-history'] = @(Suite -Exe $ordinaryHistory -Path (Join-Path $OutputDirectory 'ordinary-history-raw.tsv'))
        $plainRows['pinned-control'] = $plainRows['control']
        $plainRows['pinned-history-control'] = $plainRows['history-control']
        $plainRows['pinned-ordinary'] = $plainRows['ordinary']
        $plainRows['pinned-ordinary-history'] = $plainRows['ordinary-history']
        if ($NormalizeBuildPath) {
            $plainRows['repeat-ordinary'] = $plainRows['ordinary']
            $plainRows['repeat-ordinary-history'] = $plainRows['ordinary-history']
        }
    }
    Same-Rows $profileRows['control'] $profileRows['candidate'] $counterFields
    Same-Rows $profileRows['history-control'] $profileRows['history-candidate'] $counterFields
    if ($DeferredRepair) {
        Same-Rows $profileRows['candidate'] $profileRows['deferred'] ($counterFields + @('lazy_ordering_nodes','lazy_ordering_picks','lazy_unselected_moves'))
        Same-Rows $profileRows['history-candidate'] $profileRows['history-deferred'] ($counterFields + @('lazy_ordering_nodes','lazy_ordering_picks','lazy_unselected_moves'))
        $repairWork = @()
        foreach ($pair in @(
            @{ reference='candidate'; candidate='deferred' },
            @{ reference='history-candidate'; candidate='history-deferred' }
        )) {
            $before = $profileRows[$pair.reference]
            $after = $profileRows[$pair.candidate]
            for ($i = 0; $i -lt 20; $i++) {
                if ([long]$after[$i].lazy_ordering_comparisons -gt [long]$before[$i].lazy_ordering_comparisons) { throw 'Deferred repair increased heap comparisons in a fixture.' }
            }
            $beforeTotal = ($before | Measure-Object lazy_ordering_comparisons -Sum).Sum
            $afterTotal = ($after | Measure-Object lazy_ordering_comparisons -Sum).Sum
            if ($afterTotal -ge $beforeTotal) { throw 'Deferred repair did not remove measurable heap work.' }
            $repairWork += [ordered]@{
                reference=$pair.reference; candidate=$pair.candidate
                beforeComparisons=$beforeTotal; afterComparisons=$afterTotal
                reductionPercent=(100 * ($beforeTotal - $afterTotal) / $beforeTotal)
                interpretation='Deterministic heap-operation reduction, not speed or strength acceptance.'
            }
        }
        $repairWork | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'deferred-work.json') -Encoding UTF8
    }
    $work = @()
    foreach ($name in $(if ($isHeap) { @('candidate','history-candidate') } else { @() })) {
        $rows = $profileRows[$name]
        $unselected = ($rows | Measure-Object lazy_unselected_moves -Sum).Sum
        if ($unselected -le 0 -or ($rows | Measure-Object lazy_ordering_picks -Sum).Sum -le 0) { throw 'Lazy selection did not exercise deferred tails.' }
        $work += [ordered]@{
            variant=$name
            orderingNodes=($rows | Measure-Object lazy_ordering_nodes -Sum).Sum
            heapPicks=($rows | Measure-Object lazy_ordering_picks -Sum).Sum
            heapComparisons=($rows | Measure-Object lazy_ordering_comparisons -Sum).Sum
            unselectedTailMoves=$unselected
            interpretation='Unselected tails demonstrate on-demand selection, not fewer nodes/keys or a speed gain.'
        }
    }
    if (-not $isHeap) {
        foreach ($pair in @(
            @{ reference='control'; candidate='candidate' },
            @{ reference='history-control'; candidate='history-candidate' }
        )) {
            $before = $profileRows[$pair.reference]
            $after = $profileRows[$pair.candidate]
            $savings = [ordered]@{}
            foreach ($field in $expectedSavings) {
                for ($i = 0; $i -lt 20; $i++) {
                    if ([long]$after[$i].$field -gt [long]$before[$i].$field) { throw "Candidate increased $field work in a fixture." }
                }
                $beforeTotal = ($before | Measure-Object $field -Sum).Sum
                $afterTotal = ($after | Measure-Object $field -Sum).Sum
                if ($afterTotal -ge $beforeTotal) { throw "Candidate did not reduce $field work." }
                $savings[$field] = [ordered]@{
                    reference=$beforeTotal; candidate=$afterTotal
                    reductionPercent=(100 * ($beforeTotal - $afterTotal) / $beforeTotal)
                }
            }
            $generatorInventory = $null
            $scratchInventory = $null
            $pawnInventory = $null
            $ttInventory = $null
            if ($Experiment -eq 'tt-compact') { $ttInventory = Assert-TtLayoutRows $before $after }
            if ($Experiment -eq 'q-pawn-source') { $pawnInventory = Assert-PawnRows $before $after }
            if ($Experiment -eq 'packed-small-scratch') {
                $controlScratch=[ordered]@{}; $candidateScratch=[ordered]@{}
                foreach ($field in $scratchFields) {
                    $controlScratch[$field]=[long](($before | ForEach-Object { [long]$_.$field } | Measure-Object -Sum).Sum)
                    $candidateScratch[$field]=[long](($after | ForEach-Object { [long]$_.$field } | Measure-Object -Sum).Sum)
                }
                if ($controlScratch.scratch_small_sorts -ne 0 -or $candidateScratch.scratch_small_sorts -le 0) { throw 'Short scratch routes not isolated/exercised.' }
                $scratchInventory=[ordered]@{ control=$controlScratch; candidate=$candidateScratch; interpretation='Chosen sort routes and logical initialized array slots, not hardware stores/stack-frame size or speed proof.' }
            }
            if ($Experiment -eq 'q-source-mask') { $generatorInventory = Assert-SourceRows $before $after }
            if ($Experiment -eq 'q-legal-probe') {
                $beforeProbes = ($before | Measure-Object q_legal_probes -Sum).Sum
                $afterProbes = ($after | Measure-Object q_legal_probes -Sum).Sum
                if ($beforeProbes -ne 0 -or $afterProbes -le 0) { throw 'Unexpected legal-probe feature exercise.' }
                $generatorInventory = [ordered]@{
                    referenceCalls=($before | Measure-Object gen_calls -Sum).Sum
                    candidateCalls=($after | Measure-Object gen_calls -Sum).Sum
                    referenceCallbackMoveInventory=($before | Measure-Object generated_moves -Sum).Sum
                    candidateCallbackMoveInventory=($after | Measure-Object generated_moves -Sum).Sum
                    candidateLegalProbes=$afterProbes
                    interpretation='Includes early-probe callback inventory. More generator work is permitted and reported, not relabeled as fewer legal moves.'
                }
            }
            $work += [ordered]@{
                experiment=$Experiment; reference=$pair.reference; candidate=$pair.candidate
                depth=$MeasureDepth; targetedWork=$savings; generatorInventory=$generatorInventory; scratchInventory=$scratchInventory; pawnInventory=$pawnInventory; ttInventory=$ttInventory
                interpretation='Exact search fingerprints and non-targeted counters preserved. Operation savings are not speed or Elo proof.'
            }
        }
    }
    $work | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'ordering-work.json') -Encoding UTF8
    if ($Experiment -in @('packed-ordering','packed-small-scratch','q-pawn-source','tt-compact')) {
        $minedComparisons=0
        foreach ($pair in @(
            @{ reference=$oldControl; candidate=$control; name='mined-control' },
            @{ reference=$oldHistoryControl; candidate=$historyControl; name='mined-history-control' },
            @{ reference=$control; candidate=$candidate; name='mined-packed' },
            @{ reference=$historyControl; candidate=$historyCandidate; name='mined-history-packed' }
        )) {
            foreach ($depth in @(4,5)) {
                $directory=Join-Path $OutputDirectory "$($pair.name)-d$depth"
                & $lab compare-mined $pair.reference $pair.candidate $directory --depth $depth *> "$directory.log"
                if ($LASTEXITCODE -ne 0) { throw "Mined comparison failed: $directory" }
                $minedComparisons+=10
            }
        }
        if ($minedComparisons -ne 80) { throw 'Mined comparison inventory changed.' }
        [ordered]@{ status='PASS'; additionalMinedExactChecks=$minedComparisons; seed=20261215 } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputDirectory 'mined-verification.json')
        Get-Content -LiteralPath (Join-Path $OutputDirectory 'mined-verification.json')
    }
    $compatibilityFeatures = 'profile,pvs,quiet-history,lazy-ordering,lazy-deferred-repair,throughput-experiments,q-legal-probe,q-batch-filter,static-eval-cache,q-source-mask,reference-ordering,aspiration,packed-ordering,packed-small-scratch,q-pawn-source,tt-compact,king-capture-ordering,coach2-eval'
    Invoke-Cargo -Arguments @('test','--locked','--lib','--features',$compatibilityFeatures) -Log 'compatibility-tests.log'
    Invoke-Cargo -Arguments @('clippy','--all-targets','--locked','--features',$compatibilityFeatures,'--','-D','warnings') -Log 'compatibility-clippy.log'
    # All builds are complete. These serial timings remain descriptive on a shared host.
    $timing = @()
    $timingPairs = @(
        @{ name="control-v-$Experiment"; reference='control'; candidate='candidate'; referenceExe=$control; candidateExe=$candidate },
        @{ name="history-control-v-$Experiment"; reference='history-control'; candidate='history-candidate'; referenceExe=$historyControl; candidateExe=$historyCandidate }
    )
    if ($DeferredRepair) {
        $timingPairs = @(
            @{ name='heap-v-deferred'; reference='candidate'; candidate='deferred'; referenceExe=$candidate; candidateExe=$deferred },
            @{ name='history-heap-v-deferred'; reference='history-candidate'; candidate='history-deferred'; referenceExe=$historyCandidate; candidateExe=$historyDeferred },
            @{ name='eager-v-deferred'; reference='control'; candidate='deferred'; referenceExe=$control; candidateExe=$deferred },
            @{ name='history-eager-v-deferred'; reference='history-control'; candidate='history-deferred'; referenceExe=$historyControl; candidateExe=$historyDeferred }
        )
    }
    if ($Experiment -in @('q-legal-probe','q-batch-filter','static-eval-cache','q-source-mask','packed-ordering','packed-small-scratch','q-pawn-source','tt-compact')) {
        $timingPairs += @(
            @{ name="pinned-control-v-$Experiment"; reference='pinned-control'; candidate='candidate'; referenceExe=$oldControl; candidateExe=$candidate },
            @{ name="pinned-history-control-v-$Experiment"; reference='pinned-history-control'; candidate='history-candidate'; referenceExe=$oldHistoryControl; candidateExe=$historyCandidate },
            @{ name='ordinary-default-preservation'; reference='pinned-ordinary'; candidate='ordinary'; referenceExe=$oldOrdinary; candidateExe=$ordinary },
            @{ name='ordinary-history-preservation'; reference='pinned-ordinary-history'; candidate='ordinary-history'; referenceExe=$oldOrdinaryHistory; candidateExe=$ordinaryHistory }
        )
    }
    if ($NormalizeBuildPath) {
        $timingPairs += @(
            @{ name='aa-ordinary'; reference='ordinary'; candidate='repeat-ordinary'; referenceExe=$ordinary; candidateExe=$repeatOrdinary },
            @{ name='aa-ordinary-history'; reference='ordinary-history'; candidate='repeat-ordinary-history'; referenceExe=$ordinaryHistory; candidateExe=$repeatOrdinaryHistory }
        )
    }
    foreach ($pair in $timingPairs) {
        $rounds = @()
        $positionSamples = @{}
        for ($round = 0; $round -lt 7; $round++) {
            $measured = @{}
            $roles = if ($round % 2) { @('candidate','reference') } else { @('reference','candidate') }
            foreach ($role in $roles) {
                $name = $pair[$role]
                $rows = @(Suite -Exe $pair[$role+'Exe'] -Path (Join-Path $OutputDirectory "$($pair.name)-r$round-$role.tsv"))
                Same-Rows $plainRows[$name] $rows $fingerprint
                $measured[$role] = $rows
            }
            $referenceMs = ($measured.reference | ForEach-Object { [double]::Parse($_.elapsed_ms,[Globalization.CultureInfo]::InvariantCulture) } | Measure-Object -Sum).Sum
            $candidateMs = ($measured.candidate | ForEach-Object { [double]::Parse($_.elapsed_ms,[Globalization.CultureInfo]::InvariantCulture) } | Measure-Object -Sum).Sum
            $short = 0
            for ($i = 0; $i -lt 20; $i++) {
                $referenceTime = [double]::Parse($measured.reference[$i].elapsed_ms,[Globalization.CultureInfo]::InvariantCulture)
                $candidateTime = [double]::Parse($measured.candidate[$i].elapsed_ms,[Globalization.CultureInfo]::InvariantCulture)
                if ($referenceTime -lt 10 -or $candidateTime -lt 10) { $short++ }
                if ($round -gt 0) {
                    $id = $measured.reference[$i].id
                    if (-not $positionSamples.ContainsKey($id)) { $positionSamples[$id] = @() }
                    $positionSamples[$id] += [pscustomobject]@{ id=$id; referenceMs=$referenceTime; candidateMs=$candidateTime }
                }
            }
            $rounds += [ordered]@{ round=$round; excludedWarmup=($round -eq 0); referenceMs=$referenceMs; candidateMs=$candidateMs; ratio=($referenceMs / $candidateMs); shortPairs=$short }
        }
        $ratios = @($rounds | Where-Object { -not $_.excludedWarmup } | ForEach-Object { [double]$_.ratio })
        $referenceTotal = ($rounds | Where-Object { -not $_.excludedWarmup } | ForEach-Object { [double]$_.referenceMs } | Measure-Object -Sum).Sum
        $positions = @(foreach ($id in @($positionSamples.Keys | Sort-Object)) {
            Position-Summary -Samples @($positionSamples[$id]) -ReferenceTotal $referenceTotal
        })
        if ($positions.Count -ne 20) { throw 'Missing diagnostic position summaries.' }
        $timing += [ordered]@{
            comparison=$pair.name
            medianRatio=(Median $ratios)
            minRatio=($ratios | Measure-Object -Minimum).Minimum
            maxRatio=($ratios | Measure-Object -Maximum).Maximum
            candidateFasterRepeats=@($ratios | Where-Object { $_ -gt 1 }).Count
            rounds=$rounds
            perPosition=$positions
            candidateFasterPositions=@($positions | Where-Object { $null -ne $_.medianRatio -and $_.medianRatio -gt 1 }).Count
            candidateSlowerPositions=@($positions | Where-Object { $null -ne $_.medianRatio -and $_.medianRatio -lt 1 }).Count
        }
    }
    [ordered]@{
        recordedUtc=[DateTime]::UtcNow.ToString('o')
        cloud=[bool]$Cloud
        timingEligible=$false
        normalizedBuildPath=[bool]$NormalizeBuildPath
        depth=$MeasureDepth
        measuredRepeats=6
        excludedWarmups=1
        comparisons=$timing
        interpretation='Descriptive internal-search timings only; shared-runner noise and short searches prevent speed acceptance. Startup/Hash allocation excluded. Not Elo.'
    } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'diagnostic-timing.json') -Encoding UTF8
    [ordered]@{
        recordedUtc=[DateTime]::UtcNow.ToString('o')
        sourceCommit=$env:GITHUB_SHA
        referenceRoot=$ReferenceRoot
        referenceCommit=$env:COACH3_REFERENCE_COMMIT
        exactComparisons=$exactComparisons
        walkValidation=[bool]$WalkValidation
        walkSeed=$(if ($WalkValidation) { 20261215 } else { $null })
        normalizedBuildPath=[bool]$NormalizeBuildPath
        normalizedInputs=$normalizedInputs
        defaultFeatures=@()
        controlFeatures=@($features.control -split ',' | Where-Object { $_ })
        historyControlFeatures=@($features.historyControl -split ',' | Where-Object { $_ })
        candidateFeatures=@($features.candidate -split ',' | Where-Object { $_ })
        historyCandidateFeatures=@($features.historyCandidate -split ',' | Where-Object { $_ })
        experimentalFeature=$Experiment
        comparisonDepths=$comparisonDepths
        diagnosticDepth=$MeasureDepth
        timingEligible=$false
        binaries=@(Get-FileHash -LiteralPath (Get-ChildItem -LiteralPath $binaries -Filter '*.exe').FullName -Algorithm SHA256 | Select-Object Path,Hash)
        sourceFiles=@(Get-FileHash -LiteralPath Cargo.toml,src/search.rs,src/position.rs,src/picker.rs,src/history.rs,src/bench.rs,src/lab.rs,src/lab/walks.rs,src/fixtures.rs,src/bin/coach-lab.rs,src/eval_cache.rs,src/lib.rs -Algorithm SHA256 | Select-Object Path,Hash)
    } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'manifest.json') -Encoding UTF8
    "PASS: full release gates; $exactComparisons exact fixed-depth comparisons; exact prefixes/history; instrumentation/counter gates; compatibility checks. Timings diagnostic only." | Set-Content -LiteralPath $status
    Get-Content -LiteralPath (Join-Path $OutputDirectory 'ordering-work.json')
    if ($DeferredRepair) { Get-Content -LiteralPath (Join-Path $OutputDirectory 'deferred-work.json') }
    Get-Content -LiteralPath (Join-Path $OutputDirectory 'diagnostic-timing.json')
    Write-Output "PASS; artifacts: $OutputDirectory"
}
catch { ('FAIL: ' + $_.Exception.Message) | Set-Content -LiteralPath $status; throw }
finally {
    foreach ($name in $environment.Keys) { [Environment]::SetEnvironmentVariable($name,$environment[$name],'Process') }
    $process.PriorityClass = $oldPriority
    Pop-Location
}
