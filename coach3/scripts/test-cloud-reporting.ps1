$ErrorActionPreference = 'Stop'
$path = Join-Path $PSScriptRoot 'verify-lazy-ordering.ps1'
$tokens = $null
$errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($path,[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw "Harness parse errors: $errors" }
$functions = @($ast.FindAll({
    param($node)
    $node -is [Management.Automation.Language.FunctionDefinitionAst] -and
        $node.Name -in @('Median','Position-Summary','Feature-Context')
},$true))
if ($functions.Count -ne 3) { throw 'Reporting helper definitions missing or duplicated.' }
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
    cases=17; engineProcesses=0
} | ConvertTo-Json
