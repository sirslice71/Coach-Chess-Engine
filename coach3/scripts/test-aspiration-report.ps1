$ErrorActionPreference='Stop'
$path=Join-Path $PSScriptRoot 'verify-aspiration.ps1'
$tokens=$null; $errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile($path,[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw "Aspiration harness syntax errors: $errors" }
$wanted=@('Assert-Aspiration','Median','Timing-Total')
$functions=@($ast.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -in $wanted },$true))
if ($functions.Count -ne $wanted.Count) { throw 'Aspiration helper definitions missing/duplicated.' }
. ([scriptblock]::Create(($functions | ForEach-Object { $_.Extent.Text }) -join [Environment]::NewLine))
$aspFields=@('direct_requests','direct_interruptions','narrow_attempts','narrow_interruptions','window_successes','fail_lows','fail_highs','full_researches','research_interruptions','reported_iterations') | ForEach-Object { 'asp_'+$_ }
$valid=[ordered]@{
    depth='6'; asp_direct_requests='4'; asp_direct_interruptions='0'
    asp_narrow_attempts='2'; asp_narrow_interruptions='0'; asp_window_successes='1'
    asp_fail_lows='1'; asp_fail_highs='0'; asp_full_researches='1'
    asp_research_interruptions='0'; asp_reported_iterations='6'
}
$cases=0
Assert-Aspiration ([pscustomobject]$valid); $cases++
foreach ($field in $aspFields) {
    foreach ($bad in @('-1','garbage','','1.5','9223372036854775808')) {
        $row=[ordered]@{}
        foreach ($key in $valid.Keys) { $row[$key]=$valid[$key] }
        $row[$field]=$bad
        $rejected=$false
        try { Assert-Aspiration ([pscustomobject]$row) } catch { $rejected=$true }
        if (-not $rejected) { throw "Invalid counter accepted: $field=$bad" }
        $cases++
    }
}
foreach ($field in @('depth','asp_narrow_attempts','asp_full_researches','asp_reported_iterations','asp_research_interruptions','asp_direct_interruptions')) {
    $row=[ordered]@{}
    foreach ($key in $valid.Keys) { $row[$key]=$valid[$key] }
    $row[$field]='9'
    $rejected=$false
    try { Assert-Aspiration ([pscustomobject]$row) } catch { $rejected=$true }
    if (-not $rejected) { throw "Invalid partition accepted: $field" }
    $cases++
}
if ((Median @(3,1,2)) -ne 2 -or (Median @(4,1,3,2)) -ne 2.5) { throw 'Median arithmetic failed.' }
$cases+=2
$rounds=@([ordered]@{ referenceMs=999.0; excludedWarmup=$true })+@([ordered]@{ referenceMs=20.0; excludedWarmup=$false })*6
if ((Timing-Total $rounds) -ne 120.0) { throw 'Ordered-dictionary timing sum failed.' }
$cases++
$objects=@($rounds | ForEach-Object { [pscustomobject]$_ })
if ((Timing-Total $objects) -ne 120.0) { throw 'Object timing sum failed.' }
$cases++
foreach ($bad in @(0.0,-1.0,[double]::NaN,[double]::PositiveInfinity)) {
    $copy=@($objects | ForEach-Object { [pscustomobject]@{ referenceMs=$_.referenceMs; excludedWarmup=$_.excludedWarmup } })
    $copy[1].referenceMs=$bad
    $rejected=$false
    try { Timing-Total $copy | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Invalid timing total accepted.' }
    $cases++
}
foreach ($bad in @(
    @($objects | Select-Object -First 6),
    @($objects | ForEach-Object { [pscustomobject]@{ referenceMs=20.0; excludedWarmup=$false } })
)) {
    $rejected=$false
    try { Timing-Total $bad | Out-Null } catch { $rejected=$true }
    if (-not $rejected) { throw 'Incomplete/unwarmed timing total accepted.' }
    $cases++
}
foreach ($name in @('test-default-root-boundary.ps1','verify-lazy-ordering.ps1')) {
    $t=$null; $e=$null
    [Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot $name),[ref]$t,[ref]$e) | Out-Null
    if ($e.Count) { throw "Related script parse failure: $name" }
    $cases++
}
[ordered]@{ status='PASS'; cases=$cases; scope='Pure helper/partition/parser tests; no engine or timing' } | ConvertTo-Json
