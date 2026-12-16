$ErrorActionPreference = 'Stop'
$path = Join-Path $PSScriptRoot 'run-tt-diagnostics.ps1'
$tokens=$null; $errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile($path,[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw 'TT diagnostic parse errors.' }
$names=@('Assert-TtRow','Sum-TtRows','Tt-Percent')
$functions=@($ast.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -in $names },$true))
if ($functions.Count -ne 3) { throw 'TT helper definitions missing or duplicated.' }
. ([scriptblock]::Create(($functions | ForEach-Object { $_.Extent.Text }) -join [Environment]::NewLine))
$row = [ordered]@{
    nodes=100; qnodes=50; gen_calls=105; tt_hits=30; tt_cutoffs=6
    ttp_probes=50; ttp_empty=10; ttp_collisions=10; ttp_root_hits=1
    ttp_depth_rejected=20; ttp_exact_cutoffs=1; ttp_lower_cutoffs=2
    ttp_upper_cutoffs=3; ttp_bound_rejected=3; ttp_stores=20
    ttp_empty_stores=10; ttp_same_key_stores=5; ttp_collision_stores=5
}
Assert-TtRow ([pscustomobject]$row)
$total = Sum-TtRows @([pscustomobject]$row,[pscustomobject]$row)
if ($total.ttp_probes -ne 100 -or $total.tt_hits -ne 60 -or $total.nodes -ne 200) { throw 'TT totals lost dictionary fields.' }
if ((Tt-Percent 3 50) -ne 6 -or $null -ne (Tt-Percent 1 0)) { throw 'TT percentage denominator handling wrong.' }
$cases = 1
foreach ($field in @('nodes','qnodes','gen_calls','tt_hits','tt_cutoffs','ttp_probes','ttp_empty','ttp_collisions','ttp_root_hits','ttp_depth_rejected','ttp_exact_cutoffs','ttp_lower_cutoffs','ttp_upper_cutoffs','ttp_bound_rejected','ttp_stores','ttp_empty_stores','ttp_same_key_stores','ttp_collision_stores')) {
    $bad = [ordered]@{}
    foreach ($key in $row.Keys) { $bad[$key] = $row[$key] }
    $bad[$field] = [long]$bad[$field] + 1
    $rejected=$false
    try { Assert-TtRow ([pscustomobject]$bad) } catch { $rejected=$true }
    # Nodes and generation are bounds, not partition equalities; test invalid bounds explicitly below.
    if ($field -notin @('nodes','qnodes','gen_calls') -and -not $rejected) { throw "TT validator accepted tampered partition: $field" }
    $cases++
}
foreach ($change in @(@{field='ttp_probes'; value='NaN'},@{field='ttp_empty'; value=-1},@{field='qnodes'; value=101},@{field='gen_calls'; value=0},@{field='nodes'; value=1})) {
    $bad=[ordered]@{}
    foreach ($key in $row.Keys) { $bad[$key]=$row[$key] }
    $bad[$change.field]=$change.value
    $rejected=$false
    try { Assert-TtRow ([pscustomobject]$bad) } catch { $rejected=$true }
    if (-not $rejected) { throw "TT validator accepted invalid bound/value: $($change.field)" }
    $cases++
}
Write-Output "TT report preflight: $cases synthetic cases PASS; no engine processes."
