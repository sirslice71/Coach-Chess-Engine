$ErrorActionPreference='Stop'
$tokens=$null; $errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'run-cloud-smoke.ps1'),[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw "Smoke runner parse failure: $errors" }
$functions=@($ast.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Smoke-Features' },$true))
if ($functions.Count -ne 1) { throw 'Smoke feature helper missing/duplicated.' }
. ([scriptblock]::Create($functions[0].Extent.Text))
$probe=Smoke-Features 'q-legal-probe'
if (($probe.reference -join ',') -cne 'q-tactical-ordering,eval-tables,pvs,quiet-history,movetime-overhead' -or ($probe.candidate -join ',') -cne 'q-tactical-ordering,eval-tables,pvs,quiet-history,movetime-overhead,q-legal-probe') { throw 'Legacy probe smoke changed.' }
$packed=Smoke-Features 'packed-ordering'
$expected='q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,pvs,quiet-history,movetime-overhead'
if (($packed.reference -join ',') -cne $expected -or ($packed.candidate -join ',') -cne "$expected,packed-ordering") { throw 'Packed smoke does not isolate one treatment.' }
if (@($packed.candidate | Select-Object -Unique).Count -ne 9 -or @($packed.reference | Select-Object -Unique).Count -ne 8) { throw 'Duplicate features in match roles.' }
foreach ($feature in @('profile','static-eval-cache','aspiration','q-check-eval','lazy-ordering','reference-ordering')) {
    if ($feature -in $packed.reference -or $feature -in $packed.candidate) { throw 'Primary smoke contains forbidden extra treatment/instrumentation.' }
}
foreach ($bad in @('','pvs','aspiration','packed-ordering,aspiration','q-source-mask')) {
    $rejected=$false
    try { Smoke-Features $bad | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Unsupported smoke context accepted.' }
}
[ordered]@{ status='PASS'; cases=14; scope='Pure match-role and parser sentinels; no engine/tool/network launch.' } | ConvertTo-Json
