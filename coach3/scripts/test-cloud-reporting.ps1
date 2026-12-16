$ErrorActionPreference = 'Stop'
$path = Join-Path $PSScriptRoot 'verify-lazy-ordering.ps1'
$tokens = $null
$errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($path,[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw "Harness parse errors: $errors" }
$functions = @($ast.FindAll({
    param($node)
    $node -is [Management.Automation.Language.FunctionDefinitionAst] -and
        $node.Name -in @('Median','Position-Summary','Feature-Context','Assert-EvaluationRow','Assert-SourceRows','Assert-ScratchRow','Assert-PawnRows','Assert-TtLayoutRows')
},$true))
if ($functions.Count -ne 8) { throw 'Reporting helper definitions missing or duplicated.' }
. ([scriptblock]::Create(($functions | ForEach-Object { $_.Extent.Text }) -join [Environment]::NewLine))
$baseContext = Feature-Context -ControlFeatures '' -CandidateFeature 'eval-tables'
if ($baseContext.control -ne '' -or $baseContext.candidate -ne 'eval-tables' -or $baseContext.historyControl -ne 'pvs,quiet-history,movetime-overhead' -or $baseContext.historyCandidate -ne 'pvs,quiet-history,movetime-overhead,eval-tables') { throw 'Unflagged feature-context regression.' }
$filterContext = Feature-Context -ControlFeatures 'q-tactical-ordering' -CandidateFeature 'eval-tables'
if ($filterContext.control -ne 'q-tactical-ordering' -or $filterContext.candidate -ne 'q-tactical-ordering,eval-tables' -or $filterContext.historyControl -ne 'q-tactical-ordering,pvs,quiet-history,movetime-overhead' -or $filterContext.historyCandidate -ne 'q-tactical-ordering,pvs,quiet-history,movetime-overhead,eval-tables') { throw 'Incremental feature-context isolation regression.' }
$rejectedContext = $false
try { Feature-Context -ControlFeatures 'q-tactical-ordering' -CandidateFeature 'q-tactical-ordering' | Out-Null }
catch { $rejectedContext = $true }
if (-not $rejectedContext) { throw 'Accepted a redundant feature treatment.' }

$checkContext = Feature-Context -ControlFeatures 'q-tactical-ordering,eval-tables' -CandidateFeature 'q-check-eval'
if ($checkContext.control -ne 'q-tactical-ordering,eval-tables' -or $checkContext.candidate -ne 'q-tactical-ordering,eval-tables,q-check-eval' -or $checkContext.historyControl -ne 'q-tactical-ordering,eval-tables,pvs,quiet-history,movetime-overhead' -or $checkContext.historyCandidate -ne 'q-tactical-ordering,eval-tables,pvs,quiet-history,movetime-overhead,q-check-eval') { throw 'Unused-check-eval feature-context isolation regression.' }
$rejectedTableRepeat = $false
try { Feature-Context -ControlFeatures 'q-tactical-ordering,eval-tables' -CandidateFeature 'eval-tables' | Out-Null }
catch { $rejectedTableRepeat = $true }
if (-not $rejectedTableRepeat) { throw 'Accepted duplicate table treatment over filter/table control.' }

$probeContext = Feature-Context -ControlFeatures 'q-tactical-ordering,eval-tables' -CandidateFeature 'q-legal-probe'
if ($probeContext.control -ne 'q-tactical-ordering,eval-tables' -or $probeContext.candidate -ne 'q-tactical-ordering,eval-tables,q-legal-probe' -or $probeContext.historyControl -ne 'q-tactical-ordering,eval-tables,pvs,quiet-history,movetime-overhead' -or $probeContext.historyCandidate -ne 'q-tactical-ordering,eval-tables,pvs,quiet-history,movetime-overhead,q-legal-probe') { throw 'Legal-probe context isolation regression.' }
$rejectedProbeControl = $false
try { Feature-Context -ControlFeatures '' -CandidateFeature 'q-legal-probe' | Out-Null }
catch { $rejectedProbeControl = $true }
if (-not $rejectedProbeControl) { throw 'Accepted a legal-probe experiment without its verified control.' }

$batchContext = Feature-Context -ControlFeatures 'q-tactical-ordering,eval-tables,q-legal-probe' -CandidateFeature 'q-batch-filter'
if ($batchContext.control -ne 'q-tactical-ordering,eval-tables,q-legal-probe' -or $batchContext.candidate -ne 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter' -or $batchContext.historyCandidate -ne 'q-tactical-ordering,eval-tables,q-legal-probe,pvs,quiet-history,movetime-overhead,q-batch-filter') { throw 'Batch-filter context isolation regression.' }
foreach ($badContext in @(
    @{ control='q-tactical-ordering,eval-tables'; candidate='q-batch-filter' },
    @{ control='q-tactical-ordering,eval-tables,q-legal-probe'; candidate='q-check-eval' }
)) {
    $rejected=$false
    try { Feature-Context -ControlFeatures $badContext.control -CandidateFeature $badContext.candidate | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Accepted bundled/redundant batch-filter treatment.' }
}

$cacheContext = Feature-Context -ControlFeatures 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter' -CandidateFeature 'static-eval-cache'
if ($cacheContext.candidate -ne 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,static-eval-cache' -or $cacheContext.historyCandidate -ne 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,pvs,quiet-history,movetime-overhead,static-eval-cache') { throw 'Cache context isolation regression.' }
foreach ($badContext in @(
    @{ control='q-tactical-ordering,eval-tables,q-legal-probe'; candidate='static-eval-cache' },
    @{ control='q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter'; candidate='q-check-eval' }
)) {
    $rejected=$false
    try { Feature-Context -ControlFeatures $badContext.control -CandidateFeature $badContext.candidate | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Accepted bundled/redundant cache treatment.' }
}
$evalRow = [pscustomobject]@{ eval_calls=100; eval_computations=60; eval_cache_hits=40; eval_cache_misses=60; eval_cache_bytes=720896 }
Assert-EvaluationRow $evalRow $true
$disabledRow = [pscustomobject]@{ eval_calls=100; eval_computations=100; eval_cache_hits=0; eval_cache_misses=0; eval_cache_bytes=0 }
Assert-EvaluationRow $disabledRow $false
foreach ($field in @('eval_calls','eval_computations','eval_cache_hits','eval_cache_misses','eval_cache_bytes')) {
    $bad=$evalRow | Select-Object *
    $bad.$field = if ($field -eq 'eval_cache_bytes') { 1048577 } else { [long]$bad.$field + 1 }
    $rejected=$false
    try { Assert-EvaluationRow $bad $true } catch { $rejected=$true }
    if (-not $rejected) { throw "Accepted invalid eval accounting: $field" }
}
$rejected=$false
try { Assert-EvaluationRow $evalRow $false } catch { $rejected=$true }
if (-not $rejected) { throw 'Disabled cache accepted activity.' }

$sourceContext = Feature-Context -ControlFeatures 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter' -CandidateFeature 'q-source-mask'
if ($sourceContext.candidate -ne 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask' -or $sourceContext.historyCandidate -ne 'q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,pvs,quiet-history,movetime-overhead,q-source-mask') { throw 'Source-mask context isolation regression.' }
foreach ($badContext in @(
    @{ control='q-tactical-ordering,eval-tables,q-legal-probe'; candidate='q-source-mask' },
    @{ control='q-tactical-ordering,eval-tables'; candidate='q-source-mask' }
)) {
    $rejected=$false
    try { Feature-Context -ControlFeatures $badContext.control -CandidateFeature $badContext.candidate | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Accepted unisolated source-mask treatment.' }
}
$sourceBefore = [pscustomobject]@{ qnodes=100; gen_calls=80; generated_moves=500; q_filter_batches=120; q_source_masks=0; q_source_attack_calls=0; q_source_candidates=0; q_source_empty=0 }
$sourceAfter = [pscustomobject]@{ qnodes=100; gen_calls=60; generated_moves=300; q_filter_batches=80; q_source_masks=40; q_source_attack_calls=200; q_source_candidates=60; q_source_empty=20 }
$sourceSummary = Assert-SourceRows @($sourceBefore) @($sourceAfter)
if ($sourceSummary.sourceMasks -ne 40 -or $sourceSummary.emptyGeneratorExits -ne 20 -or $sourceSummary.referenceGenCalls - $sourceSummary.candidateGenCalls -ne 20) { throw 'Source accounting totals wrong.' }
foreach ($change in @(
    @{ field='q_source_empty'; value=21 },
    @{ field='q_source_masks'; value=19 },
    @{ field='q_source_masks'; value=101 },
    @{ field='gen_calls'; value=61 },
    @{ field='generated_moves'; value=501 },
    @{ field='q_filter_batches'; value=121 },
    @{ field='q_source_attack_calls'; value='NaN' }
)) {
    $bad=$sourceAfter | Select-Object *
    $bad.($change.field)=$change.value
    $rejected=$false
    try { Assert-SourceRows @($sourceBefore) @($bad) | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw "Accepted invalid source accounting: $($change.field)" }
}
$bad=$sourceBefore | Select-Object *
$bad.q_source_masks=1
$rejected=$false
try { Assert-SourceRows @($bad) @($sourceAfter) | Out-Null } catch { $rejected=$true }
if (-not $rejected) { throw 'Source control activity accepted.' }
$rejected=$false
try { Assert-SourceRows @($sourceBefore) @($sourceBefore) | Out-Null } catch { $rejected=$true }
if (-not $rejected) { throw 'Unexercised source experiment accepted.' }

$packedControl='q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask'
$packedContext=Feature-Context -ControlFeatures $packedControl -CandidateFeature 'packed-ordering'
if ($packedContext.control -ne $packedControl -or $packedContext.candidate -ne "$packedControl,packed-ordering" -or $packedContext.historyCandidate -ne "$packedControl,pvs,quiet-history,movetime-overhead,packed-ordering") { throw 'Packed ordering context isolation failed.' }
foreach ($badContext in @(
    @{ control=''; candidate='packed-ordering' },
    @{ control='q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter'; candidate='packed-ordering' },
    @{ control=$packedControl; candidate='static-eval-cache' },
    @{ control=$packedControl; candidate='q-source-mask' },
    @{ control=$packedControl; candidate='aspiration' }
)) {
    $rejected=$false
    try { Feature-Context -ControlFeatures $badContext.control -CandidateFeature $badContext.candidate | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Packed ordering bundled/redundant treatment accepted.' }
}

$shortControl='q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,packed-ordering'
$shortContext=Feature-Context -ControlFeatures $shortControl -CandidateFeature 'packed-small-scratch'
if ($shortContext.control -ne $shortControl -or $shortContext.candidate -ne "$shortControl,packed-small-scratch" -or $shortContext.historyCandidate -ne "$shortControl,pvs,quiet-history,movetime-overhead,packed-small-scratch") { throw 'Short scratch context isolation failed.' }
foreach ($badContext in @(
    @{ control=''; candidate='packed-small-scratch' },
    @{ control=$packedControl; candidate='packed-small-scratch' },
    @{ control=$shortControl; candidate='packed-ordering' },
    @{ control=$shortControl; candidate='aspiration' }
)) {
    $rejected=$false
    try { Feature-Context -ControlFeatures $badContext.control -CandidateFeature $badContext.candidate | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Unisolated scratch treatment accepted.' }
}
$zeroScratch=[pscustomobject]@{
    scratch_sorts=0; scratch_small_sorts=0; scratch_large_sorts=0
    scratch_moves=0; scratch_small_moves=0; scratch_large_moves=0; scratch_logical_scratch_slots=0
    order_calls=0; order_keys=0
}
Assert-ScratchRow $zeroScratch $false $false
$fullScratch=[pscustomobject]@{
    scratch_sorts=10; scratch_small_sorts=0; scratch_large_sorts=10
    scratch_moves=100; scratch_small_moves=0; scratch_large_moves=100; scratch_logical_scratch_slots=2560
    order_calls=12; order_keys=100
}
Assert-ScratchRow $fullScratch $true $false
$shortScratch=[pscustomobject]@{
    scratch_sorts=10; scratch_small_sorts=8; scratch_large_sorts=2
    scratch_moves=100; scratch_small_moves=64; scratch_large_moves=36; scratch_logical_scratch_slots=640
    order_calls=12; order_keys=100
}
Assert-ScratchRow $shortScratch $true $true
foreach ($change in @(
    @{ field='scratch_sorts'; value=11 },
    @{ field='scratch_small_moves'; value=65 },
    @{ field='scratch_logical_scratch_slots'; value=641 },
    @{ field='order_calls'; value=9 },
    @{ field='order_keys'; value=99 },
    @{ field='scratch_small_sorts'; value=-1 },
    @{ field='scratch_large_moves'; value='NaN' }
)) {
    $bad=$shortScratch | Select-Object *
    $bad.($change.field)=$change.value
    $rejected=$false
    try { Assert-ScratchRow $bad $true $true } catch { $rejected=$true }
    if (-not $rejected) { throw 'Invalid scratch accounting accepted.' }
}
$bad=$shortScratch | Select-Object *
$bad.scratch_small_moves=15; $bad.scratch_large_moves=85
$rejected=$false
try { Assert-ScratchRow $bad $true $true } catch { $rejected=$true }
if (-not $rejected) { throw 'Impossible short-list length total accepted.' }
$rejected=$false
try { Assert-ScratchRow $shortScratch $true $false } catch { $rejected=$true }
if (-not $rejected) { throw 'Control recorded short sorts.' }
$rejected=$false
try { Assert-ScratchRow $fullScratch $false $false } catch { $rejected=$true }
if (-not $rejected) { throw 'Disabled packed sort recorded activity.' }

$pawnContext=Feature-Context -ControlFeatures $shortControl -CandidateFeature 'q-pawn-source'
if ($pawnContext.candidate -ne "$shortControl,q-pawn-source" -or $pawnContext.historyCandidate -ne "$shortControl,pvs,quiet-history,movetime-overhead,q-pawn-source") { throw 'Pawn source context isolation failed.' }
foreach ($badContext in @(
    @{ control=''; candidate='q-pawn-source' },
    @{ control=$packedControl; candidate='q-pawn-source' },
    @{ control=$shortControl; candidate='q-source-mask' }
)) {
    $rejected=$false
    try { Feature-Context -ControlFeatures $badContext.control -CandidateFeature $badContext.candidate | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Bundled/redundant pawn treatment accepted.' }
}
$pawnBefore=[pscustomobject]@{ q_source_masks=10; q_source_attack_calls=100; q_pawn_maps=0; q_pawn_origins=0 }
$pawnAfter=[pscustomobject]@{ q_source_masks=10; q_source_attack_calls=70; q_pawn_maps=8; q_pawn_origins=30 }
$pawnTotals=Assert-PawnRows @($pawnBefore) @($pawnAfter)
if ($pawnTotals.bulkMaps -ne 8 -or $pawnTotals.batchedOrigins -ne 30 -or $pawnTotals.referenceAttackCalls-$pawnTotals.candidateAttackCalls -ne 30) { throw 'Pawn accounting sums failed.' }
foreach ($change in @(
    @{ field='q_source_masks'; value=11 },
    @{ field='q_source_attack_calls'; value=69 },
    @{ field='q_pawn_maps'; value=31 },
    @{ field='q_pawn_maps'; value=0 },
    @{ field='q_pawn_origins'; value='NaN' },
    @{ field='q_source_attack_calls'; value=-1 }
)) {
    $bad=$pawnAfter | Select-Object *
    $bad.($change.field)=$change.value
    $rejected=$false
    try { Assert-PawnRows @($pawnBefore) @($bad) | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Invalid pawn accounting accepted.' }
}
$bad=$pawnBefore | Select-Object *
$bad.q_pawn_maps=1
$rejected=$false
try { Assert-PawnRows @($bad) @($pawnAfter) | Out-Null } catch { $rejected=$true }
if (-not $rejected) { throw 'Pawn control recorded bulk activity.' }
$rejected=$false
try { Assert-PawnRows @($pawnBefore) @($pawnBefore) | Out-Null } catch { $rejected=$true }
if (-not $rejected) { throw 'Unexercised pawn maps accepted.' }

$ttContext=Feature-Context -ControlFeatures $shortControl -CandidateFeature 'tt-compact'
if ($ttContext.candidate -ne "$shortControl,tt-compact" -or $ttContext.historyCandidate -ne "$shortControl,pvs,quiet-history,movetime-overhead,tt-compact") { throw 'Compact TT feature isolation failed.' }
foreach ($badContext in @(
    @{ control=''; candidate='tt-compact' },
    @{ control=$packedControl; candidate='tt-compact' },
    @{ control=$shortControl; candidate='quiet-history' }
)) {
    $rejected=$false
    try { Feature-Context -ControlFeatures $badContext.control -CandidateFeature $badContext.candidate | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Unisolated TT storage treatment accepted.' }
}
$wideTt=[pscustomobject]@{ tt_entries='1048576'; tt_entry_bytes='24'; tt_reference_entry_bytes='24'; tt_table_bytes='25165824' }
$compactTt=[pscustomobject]@{ tt_entries='1048576'; tt_entry_bytes='16'; tt_reference_entry_bytes='24'; tt_table_bytes='16777216' }
$layout=Assert-TtLayoutRows (@($wideTt)*20) (@($compactTt)*20)
if ($layout.entries -ne 1048576 -or $layout.controlTableBytes -ne 25165824 -or $layout.candidateTableBytes -ne 16777216 -or [Math]::Abs($layout.reductionPercent-100.0/3) -gt 0.000001) { throw 'TT allocation summary arithmetic failed.' }
foreach ($change in @(
    @{ field='tt_entries'; value='2097152' },
    @{ field='tt_entry_bytes'; value='24' },
    @{ field='tt_reference_entry_bytes'; value='16' },
    @{ field='tt_table_bytes'; value='1' },
    @{ field='tt_table_bytes'; value='NaN' },
    @{ field='tt_entries'; value='0' }
)) {
    $bad=$compactTt | Select-Object *
    $bad.($change.field)=$change.value
    $rejected=$false
    try { Assert-TtLayoutRows (@($wideTt)*20) (@($bad)*20) | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Invalid TT memory accounting accepted.' }
}
$bad=$wideTt | Select-Object *
$bad.tt_entry_bytes='16'; $bad.tt_table_bytes='16777216'
$rejected=$false
try { Assert-TtLayoutRows (@($bad)*20) (@($compactTt)*20) | Out-Null } catch { $rejected=$true }
if (-not $rejected) { throw 'Control representation silently narrowed.' }
$rejected=$false
try { Assert-TtLayoutRows (@($wideTt)*19) (@($compactTt)*20) | Out-Null } catch { $rejected=$true }
if (-not $rejected) { throw 'Incomplete TT memory corpus accepted.' }

$rounds = @([ordered]@{ excludedWarmup=$true; referenceMs=999.0 })
for ($round=1; $round -le 6; $round++) {
    $rounds += [ordered]@{ excludedWarmup=$false; referenceMs=20.0 }
}
$legacyTotal = $null
$legacyError = $null
try { $legacyTotal = ($rounds | Where-Object { -not $_.excludedWarmup } | Measure-Object referenceMs -Sum).Sum }
catch { $legacyError = $_.Exception.Message }
$referenceTotal = ($rounds | Where-Object { -not $_.excludedWarmup } | ForEach-Object { [double]$_.referenceMs } | Measure-Object -Sum).Sum
$positionSamples = @{}
$positionSamples['synthetic'] = @([pscustomobject]@{ id='synthetic'; referenceMs=20.0; candidateMs=10.0 }) * 6
$id = 'synthetic'
$legacyCallCount = @($positionSamples[$id]).Count
$summary = Position-Summary -Samples @($positionSamples[$id]) -ReferenceTotal $referenceTotal
if ($referenceTotal -ne 120 -or $summary.measuredPairs -ne 6 -or $summary.medianRatio -ne 2 -or $summary.referenceTimeSharePercent -ne 100) { throw 'Ordered-round aggregation or indexed-sample binding regression.' }
$zero = @([pscustomobject]@{ id='zero'; referenceMs=0.0; candidateMs=0.0 }) * 6
$summary = Position-Summary -Samples $zero -ReferenceTotal 120.0
if ($summary.validRatios -ne 0 -or $null -ne $summary.medianRatio -or $summary.shortPairs -ne 6) { throw 'Rounded-zero reporting regression.' }
$badSets = @(
    @{ name='incomplete'; samples=@($zero | Select-Object -First 5); total=120.0 },
    @{ name='zero-total'; samples=$zero; total=0.0 },
    @{ name='mixed-ids'; samples=(@($zero | Select-Object -First 5) + @([pscustomobject]@{ id='other'; referenceMs=1.0; candidateMs=1.0 })); total=120.0 },
    @{ name='negative'; samples=(@([pscustomobject]@{ id='zero'; referenceMs=-1.0; candidateMs=1.0 }) * 6); total=120.0 },
    @{ name='nan'; samples=(@([pscustomobject]@{ id='zero'; referenceMs=[double]::NaN; candidateMs=1.0 }) * 6); total=120.0 }
)
foreach ($case in $badSets) {
    $rejected = $false
    try { Position-Summary -Samples $case.samples -ReferenceTotal $case.total | Out-Null }
    catch { $rejected = $true }
    if (-not $rejected) { throw "Accepted invalid reporting samples: $($case.name)" }
}
[ordered]@{
    result='PASS'; legacyOrderedDictionaryTotal=$legacyTotal; legacyError=$legacyError
    explicitNumericTotal=$referenceTotal; indexedSampleCount=$legacyCallCount
    cases=91; engineProcesses=0
} | ConvertTo-Json
