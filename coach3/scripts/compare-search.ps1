param(
    [string]$Reference,
    [string]$Candidate,
    [string]$Lab,
    [ValidateRange(1,6)][int]$Depth=3,
    [ValidateRange(1,19)][int]$Repeats=1,
    [string]$OutputDirectory,
    [switch]$Timing,
    [switch]$IdleConfirmed
)
$ErrorActionPreference = 'Stop'
if ($Timing -and -not $IdleConfirmed) { throw 'Timing runs require -Timing -IdleConfirmed. Do not run them during other matches.' }
if ($Timing -and $Repeats -lt 3) { throw 'Timing runs require at least 3 measured repeats; 6 or more recommended.' }
$root = Split-Path -Parent $PSScriptRoot
if (-not $Reference) { $Reference = Join-Path $root 'artifacts\binaries\coach-bootstrap.exe' }
if (-not $Candidate) { $Candidate = Join-Path $root 'artifacts\binaries\coach-ordering-candidate.exe' }
if (-not $Lab) { $Lab = Join-Path $root 'artifacts\binaries\coach-lab.exe' }
foreach ($file in @($Reference,$Candidate,$Lab)) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Required executable missing: $file" }
}
$Reference = (Resolve-Path -LiteralPath $Reference).Path
$Candidate = (Resolve-Path -LiteralPath $Candidate).Path
$Lab = (Resolve-Path -LiteralPath $Lab).Path
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $root ('artifacts\compare\' + (Get-Date -Format 'yyyyMMdd-HHmmss-fffffff')) }
$OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
$totalRepeats = $Repeats + [int][bool]$Timing
$arguments = @('compare',$Reference,$Candidate,$OutputDirectory,'--depth',"$Depth",'--repeats',"$totalRepeats")
if ($Timing) { $arguments += '--idle-confirmed' }
$metadata = [ordered]@{
    createdUtc=[DateTime]::UtcNow.ToString('o'); reference=$Reference; candidate=$Candidate
    referenceSha256=(Get-FileHash -LiteralPath $Reference -Algorithm SHA256).Hash
    candidateSha256=(Get-FileHash -LiteralPath $Candidate -Algorithm SHA256).Hash
    labSha256=(Get-FileHash -LiteralPath $Lab -Algorithm SHA256).Hash
    depth=$Depth; measuredRepeats=$Repeats; warmupRepeats=[int][bool]$Timing
    timingEligible=[bool]$Timing; execution='single concurrent search, below-normal engine priority'
    buildRequirement='Use uninstrumented binaries for timing. Profile builds are diagnostics only.'
    arguments=$arguments
}
if ($Timing -and $metadata.referenceSha256 -eq $metadata.candidateSha256) { throw 'Identical binaries are not a speed candidate comparison.' }
$process=[Diagnostics.Process]::GetCurrentProcess()
$oldPriority=$process.PriorityClass
try {
    $process.PriorityClass='BelowNormal'
    & $Lab @arguments
    $code=$LASTEXITCODE
}
finally { $process.PriorityClass=$oldPriority }
if (Test-Path -LiteralPath $OutputDirectory) {
    $metadata | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'metadata.json') -Encoding UTF8
}
if ($code -ne 0) { throw "Search comparison failed ($code); inspect run artifacts." }
if ($Timing) {
    $report = & (Join-Path $PSScriptRoot 'summarize-timing.ps1') -RunDirectory $OutputDirectory
    $report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'timing-summary.json') -Encoding UTF8
    $report.repeats | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputDirectory 'timing-repeats.json') -Encoding UTF8
    $report.repeats | Format-Table -AutoSize
    $report | Select-Object medianCorpusSpeedRatio,medianCorpusTimeReductionPercent,minCorpusSpeedRatio,maxCorpusSpeedRatio,candidateFasterPositions,candidateSlowerPositions,shortMeasuredPairs | Format-List
    foreach ($warning in $report.warnings) { Write-Output $warning }
}
Write-Output "Saved: $OutputDirectory"
