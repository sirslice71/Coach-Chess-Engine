$ErrorActionPreference='Stop'
$tokens=$null; $errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'run-tt-first-diagnostic.ps1'),[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw "TT-first diagnostic parse failure: $errors" }
$functions=@($ast.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -in @('Assert-OpportunityRow','Opportunity-Summary') },$true))
if ($functions.Count -ne 2) { throw 'Opportunity helpers missing/duplicated.' }
. ([scriptblock]::Create(($functions | ForEach-Object { $_.Extent.Text }) -join [Environment]::NewLine))
$valid=[pscustomobject]@{
    order_calls='12'; order_keys='150'; ttord_main_sorts='10'; ttord_main_moves='100'
    ttord_tt_first_eligible='5'; ttord_tt_first_cutoffs='3'; ttord_tt_first_tail_keys='20'
    ttord_root_eligible='2'; ttord_root_cutoffs='1'; ttord_root_tail_keys='4'
    ttord_null_eligible='3'; ttord_null_cutoffs='2'
}
Assert-OpportunityRow $valid
$summary=Opportunity-Summary @($valid,$valid)
if ($summary.counters.order_keys -ne 300 -or $summary.counters.ttord_tt_first_tail_keys -ne 40 -or $summary.nonMainOrderingKeys -ne 100 -or [Math]::Abs($summary.tailKeyOpportunityPercent-100.0*40/300) -gt 0.000001) { throw 'Opportunity denominator/summary arithmetic failed.' }
$cases=2
foreach ($field in @('ttord_main_sorts','ttord_main_moves','ttord_tt_first_eligible','ttord_tt_first_cutoffs','ttord_tt_first_tail_keys','ttord_root_eligible','ttord_root_cutoffs','ttord_root_tail_keys','ttord_null_eligible','ttord_null_cutoffs','order_calls','order_keys')) {
    foreach ($bad in @('-1','NaN','','9223372036854775808')) {
        $row=$valid | Select-Object *
        $row.$field=$bad
        $rejected=$false
        try { Assert-OpportunityRow $row } catch { $rejected=$true }
        if (-not $rejected) { throw 'Invalid opportunity counter accepted.' }
        $cases++
    }
}
foreach ($change in @(
    @{ field='order_calls'; value='9' }, @{ field='order_keys'; value='99' },
    @{ field='ttord_main_moves'; value='19' }, @{ field='ttord_main_moves'; value='3000' },
    @{ field='ttord_tt_first_eligible'; value='11' }, @{ field='ttord_tt_first_cutoffs'; value='6' },
    @{ field='ttord_tt_first_tail_keys'; value='2' }, @{ field='ttord_tt_first_tail_keys'; value='98' },
    @{ field='ttord_root_cutoffs'; value='3' }, @{ field='ttord_root_tail_keys'; value='21' },
    @{ field='ttord_null_eligible'; value='6' }, @{ field='ttord_null_cutoffs'; value='4' }
)) {
    $row=$valid | Select-Object *
    $row.($change.field)=$change.value
    $rejected=$false
    try { Assert-OpportunityRow $row } catch { $rejected=$true }
    if (-not $rejected) { throw 'Impossible opportunity partition accepted.' }
    $cases++
}
$zero=$valid | Select-Object *
foreach ($property in $zero.PSObject.Properties) { $zero.($property.Name)='0' }
Assert-OpportunityRow $zero
$cases++
$rejected=$false
try { Opportunity-Summary @($zero) | Out-Null } catch { $rejected=$true }
if (-not $rejected) { throw 'Zero aggregate denominator accepted.' }
$cases++
[ordered]@{ status='PASS'; cases=$cases; scope='Pure opportunity-counter and denominator sentinels; no engine launch.' } | ConvertTo-Json
