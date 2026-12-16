$ErrorActionPreference = 'Stop'
$tokens=$null; $errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'verify-q-ablation.ps1'),[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw "Ablation parse errors: $errors" }
$functions=@($ast.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -in @('Get-AblationPlan','Assert-Child','Assert-Rows') },$true))
if ($functions.Count -ne 3) { throw 'Ablation pure helper definitions missing/duplicated.' }
. ([scriptblock]::Create(($functions | ForEach-Object { $_.Extent.Text }) -join [Environment]::NewLine))
$plan=Get-AblationPlan
if ($plan.variants.Count -ne 15 -or $plan.canonical.Count -ne 13 -or $plan.timing.Count -ne 22) { throw 'Ablation plan sizes changed.' }
if (@($plan.variants.id | Select-Object -Unique).Count -ne 15) { throw 'Duplicate build IDs.' }
if (@($plan.timing.id | Select-Object -Unique).Count -ne 22) { throw 'Duplicate timing pair IDs.' }
$variants=@{}
foreach ($variant in $plan.variants) {
    $variants[$variant.id]=$variant
    if ($variant.id -notmatch '^[a-z-]+$' -or $variant.source -notin @('reference','preprobe','option','plain','isolated')) { throw 'Unsafe variant ID/source.' }
}
foreach ($pair in @($plan.canonical)+@($plan.timing)) {
    if (-not $variants.ContainsKey($pair.reference) -or -not $variants.ContainsKey($pair.candidate)) { throw 'Unknown comparison variant.' }
    if ($variants[$pair.reference].context -cne $variants[$pair.candidate].context) { throw 'Mixed search policies in an exact comparison.' }
}
$probes=@($plan.variants | Where-Object { $_.features -match 'q-legal-probe' })
if ($probes.Count -ne 3 -or @($probes | Where-Object { $_.source -notin @('option','plain','isolated') -or $_.context -ne 'history' }).Count) { throw 'Probe feature context is not isolated.' }
foreach ($pair in @($plan.canonical | Where-Object { $_.id -like 'aa-*' })) {
    $a=$variants[$pair.reference]; $b=$variants[$pair.candidate]
    if ($a.source -cne $b.source -or $a.features -cne $b.features) { throw 'A/A inputs differ.' }
}
Assert-Child 'C:\ablation\reports\source' 'C:\ablation\reports'
foreach ($bad in @('C:\ablation\reports','C:\ablation\reports-other\source','C:\ablation\reports\..\outside')) {
    $rejected=$false
    try { Assert-Child $bad 'C:\ablation\reports' }
    catch { $rejected=$true }
    if (-not $rejected) { throw 'Unsafe staging path accepted.' }
}
$rows=@(0..19 | ForEach-Object { [pscustomobject]@{ id="case-$_"; depth='5'; nodes='123'; score='0'; bestmove='e2e4'; pv='e2e4' } })
Assert-Rows $rows $rows
$changed=@($rows | Select-Object *)
$changed[3].score='1'
$reversed=@($rows)
[array]::Reverse($reversed)
$duplicated=@($rows | Select-Object *)
$duplicated[4].id=$duplicated[3].id
foreach ($case in @(
    @{ name='score'; rows=$changed },
    @{ name='order'; rows=$reversed },
    @{ name='duplicate'; rows=$duplicated },
    @{ name='missing'; rows=@($rows | Select-Object -First 19) }
)) {
    $rejected=$false
    try { Assert-Rows $rows $case.rows }
    catch { $rejected=$true }
    if (-not $rejected) { throw "Accepted invalid fingerprint rows: $($case.name)" }
}
[ordered]@{ result='PASS'; variants=15; canonicalPairs=13; exactComparisons=(13*(20*3+32*2)); timingPairs=22; engineProcesses=0; scope='Plan, context, path and fingerprint preflight only.' } | ConvertTo-Json
