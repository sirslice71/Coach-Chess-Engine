param([Parameter(Mandatory=$true)][string]$Reference,[Parameter(Mandatory=$true)][string]$Candidate)
$ErrorActionPreference = 'Stop'
$a = @(Import-Csv -LiteralPath $Reference -Delimiter "`t")
$b = @(Import-Csv -LiteralPath $Candidate -Delimiter "`t")
if ($a.Count -ne 20 -or $b.Count -ne 20) { throw 'Expected 20 distinct search fixtures per profile.' }
if (@($a.id | Sort-Object -Unique).Count -ne 20 -or @($b.id | Sort-Object -Unique).Count -ne 20) { throw 'Duplicate fixture IDs.' }
$fields = @('id','depth','nodes','score','bestmove','pv','gen_calls','eval_calls','order_calls','generated_moves','qnodes','tt_hits','tt_cutoffs')
$differences = Compare-Object $a $b -Property $fields
if ($differences) { $differences | Format-Table; throw 'Search fingerprint or non-ordering operation counts changed.' }
$old = ($a | Measure-Object -Property order_keys -Sum).Sum
$new = ($b | Measure-Object -Property order_keys -Sum).Sum
[PSCustomObject]@{
    Positions = 20
    Fingerprint = 'Identical depth/nodes/score/bestmove/PV and all non-key counters'
    ReferenceOrderingKeys = $old
    CandidateOrderingKeys = $new
    KeyReductionPercent = $(if ($old -gt 0) { [Math]::Round(100 * (1 - $new/$old), 3) } else { 0 })
    Timing = 'Instrumentation and concurrent matches invalidate a wall-time speed claim.'
}
