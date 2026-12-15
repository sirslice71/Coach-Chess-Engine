param([Parameter(Mandatory=$true)][string]$RunDirectory)
$ErrorActionPreference = 'Stop'
$culture = [Globalization.CultureInfo]::InvariantCulture
function Get-Median([double[]]$Values) {
    $sorted = @($Values | Sort-Object)
    if (-not $sorted.Count) { throw 'No timing samples.' }
    $middle = [int][Math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { return $sorted[$middle] }
    return ($sorted[$middle - 1] + $sorted[$middle]) / 2
}
$metadata = Get-Content -LiteralPath (Join-Path $RunDirectory 'metadata.json') -Raw | ConvertFrom-Json
if ($metadata.timingEligible -isnot [bool] -or -not $metadata.timingEligible) { throw 'Run is not timing eligible.' }
if ($metadata.warmupRepeats -ne 1 -or $metadata.measuredRepeats -lt 3 -or $metadata.measuredRepeats -gt 19) { throw 'Require one warmup and 3..19 measured repeats.' }
if ($metadata.depth -lt 1 -or $metadata.depth -gt 6) { throw 'Invalid comparison depth.' }
foreach ($name in @('referenceSha256','candidateSha256','labSha256')) {
    if ($metadata.$name -notmatch '^[a-fA-F0-9]{64}$') { throw "Missing/invalid $name." }
}
if ($metadata.referenceSha256 -eq $metadata.candidateSha256) { throw 'Identical binaries are not a speed comparison.' }
$totalRepeats = [int]$metadata.measuredRepeats + 1
$expectedPairs = $totalRepeats * 20
$status = (Get-Content -LiteralPath (Join-Path $RunDirectory 'status.txt') -Raw).Trim()
if ($status -cne "PASS $expectedPairs comparisons; timing_eligible=true") { throw 'Run status is incomplete, failed or inconsistent.' }
if (-not [string]::IsNullOrWhiteSpace((Get-Content -LiteralPath (Join-Path $RunDirectory 'differences.txt') -Raw))) { throw 'Search differences are present.' }
$config = @{}
foreach ($line in Get-Content -LiteralPath (Join-Path $RunDirectory 'config.txt')) {
    $parts = $line.Split('=',2)
    if ($parts.Count -eq 2) {
        if ($config.ContainsKey($parts[0])) { throw 'Duplicate comparison configuration field.' }
        $config[$parts[0]] = $parts[1]
    }
}
foreach ($entry in @{ depth="$($metadata.depth)"; repeats="$totalRepeats"; hash_mb='32'; threads='1'; concurrency='1'; timing_eligible='true' }.GetEnumerator()) {
    if ($config[$entry.Key] -cne $entry.Value) { throw "Comparison configuration mismatch: $($entry.Key)." }
}
$rows = @(Import-Csv -LiteralPath (Join-Path $RunDirectory 'fingerprints.tsv') -Delimiter "`t")
if ($rows.Count -ne $expectedPairs * 2) { throw 'Timing sample count mismatch.' }
$samples = @{}
$ids = @{}
foreach ($row in $rows) {
    $repeat=0; $depth=0; $nodes=[UInt64]0; $ms=0.0
    if (-not [int]::TryParse($row.repeat,[ref]$repeat) -or $repeat -lt 0 -or $repeat -ge $totalRepeats) { throw 'Invalid repeat index.' }
    if ($row.role -cnotin @('reference','candidate')) { throw 'Unexpected engine role.' }
    if ($row.id -notmatch '^[a-z0-9-]+$') { throw 'Invalid fixture ID.' }
    if (-not [int]::TryParse($row.depth,[ref]$depth) -or $depth -ne $metadata.depth) { throw 'Search depth mismatch.' }
    if (-not [UInt64]::TryParse($row.nodes,[ref]$nodes) -or $row.score -notmatch '^(cp|mate) -?\d+$' -or $row.bestmove -notmatch '^([a-h][1-8][a-h][1-8][qrbn]?|0000)$') { throw 'Invalid search fingerprint.' }
    if (-not [double]::TryParse($row.elapsed_ms,[Globalization.NumberStyles]::Float,$culture,[ref]$ms) -or [double]::IsNaN($ms) -or [double]::IsInfinity($ms) -or $ms -le 0) { throw 'Invalid/zero timing; increase depth if samples round to zero.' }
    $key = "$repeat/$($row.id)/$($row.role)"
    if ($samples.ContainsKey($key)) { throw 'Duplicate timing sample.' }
    $samples[$key] = [PSCustomObject]@{
        ms=$ms; fingerprint=(@($row.depth,$row.nodes,$row.score,$row.bestmove,$row.pv) -join "`t")
    }
    if ($repeat -eq 0) { $ids[$row.id]=$true }
}
if ($ids.Count -ne 20) { throw 'Expected 20 distinct fixtures in warmup.' }
$repeatRows = @()
$positionSamples = @{}
$shortPairs = 0
for ($repeat=0; $repeat -lt $totalRepeats; $repeat++) {
    $referenceMs=0.0; $candidateMs=0.0
    foreach ($id in @($ids.Keys | Sort-Object)) {
        $reference=$samples["$repeat/$id/reference"]
        $candidate=$samples["$repeat/$id/candidate"]
        if ($null -eq $reference -or $null -eq $candidate) { throw "Missing paired sample: $repeat/$id." }
        if ($reference.fingerprint -cne $candidate.fingerprint -or $reference.fingerprint -cne $samples["0/$id/reference"].fingerprint) { throw "Changed search fingerprint: $repeat/$id." }
        if ($repeat -eq 0) { continue }
        $referenceMs += $reference.ms
        $candidateMs += $candidate.ms
        if ([Math]::Min($reference.ms,$candidate.ms) -lt 10) { $shortPairs++ }
        if (-not $positionSamples.ContainsKey($id)) { $positionSamples[$id]=@() }
        $positionSamples[$id] += $reference.ms / $candidate.ms
    }
    if ($repeat -gt 0) {
        $repeatRows += [PSCustomObject]@{ repeat=$repeat; referenceMs=$referenceMs; candidateMs=$candidateMs; speedRatio=$referenceMs/$candidateMs }
    }
}
$positions = @(foreach ($id in @($ids.Keys | Sort-Object)) {
    $ratios = @($positionSamples[$id])
    [PSCustomObject]@{ id=$id; medianSpeedRatio=(Get-Median $ratios); minSpeedRatio=($ratios | Measure-Object -Minimum).Minimum; maxSpeedRatio=($ratios | Measure-Object -Maximum).Maximum }
})
$repeatRatios = @($repeatRows | ForEach-Object speedRatio)
$medianRatio = Get-Median $repeatRatios
$warnings = @('Descriptive corpus timings only: not a confidence interval, Elo estimate or automatic acceptance.')
if ($shortPairs) { $warnings += "$shortPairs measured pairs include a search shorter than 10 ms; transport/scheduling noise may dominate." }
$fasterRepeats = @($repeatRows | Where-Object speedRatio -gt 1).Count
if ($fasterRepeats -gt 0 -and $fasterRepeats -lt $repeatRows.Count) { $warnings += 'Repeat totals disagree on whether the candidate is faster; collect independent idle evidence.' }
[PSCustomObject]@{
    schemaVersion=1; timingEligible=$true; measuredRepeats=$metadata.measuredRepeats; warmupRepeatsExcluded=1
    positions=20; fingerprintValidation='identical across roles and all repeats'
    referenceSha256=$metadata.referenceSha256; candidateSha256=$metadata.candidateSha256; labSha256=$metadata.labSha256
    buildPrerequisite='Uninstrumented binaries and idle machine are required; recorded flags do not independently prove either.'
    medianCorpusSpeedRatio=$medianRatio; medianCorpusTimeReductionPercent=100*(1-1/$medianRatio)
    minCorpusSpeedRatio=($repeatRatios | Measure-Object -Minimum).Minimum; maxCorpusSpeedRatio=($repeatRatios | Measure-Object -Maximum).Maximum
    candidateFasterRepeats=$fasterRepeats; candidateFasterPositions=@($positions | Where-Object medianSpeedRatio -gt 1).Count
    candidateSlowerPositions=@($positions | Where-Object medianSpeedRatio -lt 1).Count
    candidateTiedPositions=@($positions | Where-Object medianSpeedRatio -eq 1).Count
    shortMeasuredPairs=$shortPairs; repeats=$repeatRows; perPosition=$positions; warnings=$warnings
}
