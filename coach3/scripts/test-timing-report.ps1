$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$testRoot=Join-Path $root ('artifacts\timing-report-tests\'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $testRoot -Force | Out-Null
$reportScript=Join-Path $PSScriptRoot 'summarize-timing.ps1'
$caseCount=0
function New-Fixture([string]$Name) {
    $path=Join-Path $testRoot $Name
    New-Item -ItemType Directory -Path $path | Out-Null
    [ordered]@{ timingEligible=$true; depth=4; measuredRepeats=3; warmupRepeats=1; referenceSha256=('a'*64); candidateSha256=('b'*64); labSha256=('c'*64) } |
        ConvertTo-Json | Set-Content -LiteralPath (Join-Path $path 'metadata.json') -Encoding UTF8
    'PASS 80 comparisons; timing_eligible=true' | Set-Content -LiteralPath (Join-Path $path 'status.txt')
    '' | Set-Content -LiteralPath (Join-Path $path 'differences.txt')
    @('depth=4','repeats=4','hash_mb=32','threads=1','concurrency=1','timing_eligible=true') | Set-Content -LiteralPath (Join-Path $path 'config.txt')
    $rows=@(foreach ($repeat in 0..3) {
        foreach ($id in 1..20) {
            foreach ($role in @('reference','candidate')) {
                # Deliberately terrible warmup must not affect measured summaries.
                $ms=if ($repeat -eq 0) { if ($role -eq 'reference') { 1 } else { 1000 } } else { if ($role -eq 'reference') { 100 } else { 80 } }
                [PSCustomObject]@{ repeat="$repeat"; id="fixture-$id"; role=$role; depth='4'; nodes='123'; score='cp 12'; bestmove='e2e4'; pv='e2e4 e7e5'; elapsed_ms="$ms" }
            }
        }
    })
    $rows | Export-Csv -LiteralPath (Join-Path $path 'fingerprints.tsv') -Delimiter "`t" -NoTypeInformation
    return $path
}
function Set-Rows([string]$Path,[object[]]$Rows) { $Rows | Export-Csv -LiteralPath (Join-Path $Path 'fingerprints.tsv') -Delimiter "`t" -NoTypeInformation }
function Assert-Rejected([string]$Name,[scriptblock]$Mutate) {
    $path=New-Fixture $Name
    & $Mutate $path
    $rejected=$false
    try { & $reportScript -RunDirectory $path | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw "Unsafe fixture accepted: $Name" }
    $script:caseCount++
}
$path=New-Fixture 'uniform-speedup'
$report=& $reportScript -RunDirectory $path
if ($report.medianCorpusSpeedRatio -ne 1.25 -or [Math]::Abs($report.medianCorpusTimeReductionPercent-20) -gt 0.000001 -or $report.candidateFasterPositions -ne 20 -or $report.shortMeasuredPairs -ne 0 -or $report.candidateFasterRepeats -ne 3) { throw 'Incorrect ratio, time reduction or warmup exclusion.' }
$caseCount++
$path=New-Fixture 'mixed-repeats'
$rows=@(Import-Csv -LiteralPath (Join-Path $path 'fingerprints.tsv') -Delimiter "`t")
foreach ($row in $rows) { if ($row.repeat -eq '2' -and $row.role -eq 'candidate') { $row.elapsed_ms='125' } }
Set-Rows $path $rows
$report=& $reportScript -RunDirectory $path
if ($report.candidateFasterRepeats -ne 2 -or $report.warnings.Count -lt 2 -or $report.minCorpusSpeedRatio -ne 0.8) { throw 'Mixed results were not flagged.' }
$caseCount++
$path=New-Fixture 'slow-position-short-sample'
$rows=@(Import-Csv -LiteralPath (Join-Path $path 'fingerprints.tsv') -Delimiter "`t")
foreach ($row in $rows) {
    if ($row.repeat -ne '0' -and $row.id -eq 'fixture-1' -and $row.role -eq 'candidate') { $row.elapsed_ms='200' }
    if ($row.repeat -ne '0' -and $row.id -eq 'fixture-2') { $row.elapsed_ms='1' }
}
Set-Rows $path $rows
$report=& $reportScript -RunDirectory $path
if ($report.candidateSlowerPositions -ne 1 -or $report.candidateTiedPositions -ne 1 -or $report.shortMeasuredPairs -ne 3) { throw 'Position regression/short samples not identified.' }
$caseCount++
Assert-Rejected 'ineligible' { param($p) $m=Get-Content (Join-Path $p 'metadata.json') -Raw | ConvertFrom-Json; $m.timingEligible=$false; $m | ConvertTo-Json | Set-Content (Join-Path $p 'metadata.json') }
Assert-Rejected 'identical-binaries' { param($p) $m=Get-Content (Join-Path $p 'metadata.json') -Raw | ConvertFrom-Json; $m.candidateSha256=$m.referenceSha256; $m | ConvertTo-Json | Set-Content (Join-Path $p 'metadata.json') }
Assert-Rejected 'incomplete' { param($p) 'INCOMPLETE' | Set-Content (Join-Path $p 'status.txt') }
Assert-Rejected 'differences' { param($p) 'Changed PV' | Set-Content (Join-Path $p 'differences.txt') }
Assert-Rejected 'wrong-config' { param($p) (Get-Content (Join-Path $p 'config.txt')).Replace('concurrency=1','concurrency=4') | Set-Content (Join-Path $p 'config.txt') }
Assert-Rejected 'missing-sample' { param($p) $r=@(Import-Csv (Join-Path $p 'fingerprints.tsv') -Delimiter "`t"); Set-Rows $p $r[1..159] }
Assert-Rejected 'duplicate-sample' { param($p) $r=@(Import-Csv (Join-Path $p 'fingerprints.tsv') -Delimiter "`t"); $r[159]=$r[158]; Set-Rows $p $r }
Assert-Rejected 'changed-pv' { param($p) $r=@(Import-Csv (Join-Path $p 'fingerprints.tsv') -Delimiter "`t"); $r[159].pv='d2d4'; Set-Rows $p $r }
Assert-Rejected 'changed-both-roles' { param($p) $r=@(Import-Csv (Join-Path $p 'fingerprints.tsv') -Delimiter "`t"); $r[158].nodes='124'; $r[159].nodes='124'; Set-Rows $p $r }
foreach ($badTime in @('NaN','Infinity','0','-1','not-a-number')) {
    Assert-Rejected ('bad-time-'+$badTime) { param($p) $r=@(Import-Csv (Join-Path $p 'fingerprints.tsv') -Delimiter "`t"); $r[159].elapsed_ms=$badTime; Set-Rows $p $r }
}
Write-Output "Timing report: $caseCount synthetic scenarios PASS. No engines or timed benchmarks launched."
