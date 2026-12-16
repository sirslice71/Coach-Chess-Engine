$ErrorActionPreference='Stop'
$scriptPath=Join-Path $PSScriptRoot 'verify-king-ordering.ps1'
$tokens=$null; $errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile($scriptPath,[ref]$tokens,[ref]$errors)
if ($errors.Count) { $errors | ForEach-Object { Write-Host $_ }; throw 'King harness syntax failed.' }
$source=Get-Content -LiteralPath $scriptPath -Raw
$assertions=0
function Check([bool]$Condition,[string]$Message) {
    $script:assertions++
    if (-not $Condition) { throw $Message }
}
foreach ($name in @('Exe','Suite','Same-Rows','Timing-Total','Median')) {
    $definition=@($ast.FindAll({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name },$true))
    Check ($definition.Count -eq 1) "Missing/duplicate helper: $name"
    . ([scriptblock]::Create($definition[0].Extent.Text))
}
$root=Join-Path ([IO.Path]::GetTempPath()) 'coach3-preflight-not-created'
$full=Join-Path $root 'artifacts\throughput-cloud'
$binaries=Join-Path $root 'artifacts\king-ordering-cloud\binaries'
$binaryRoles=@{ 'base-control'='control'; 'base-pinned'='parent-control'; 'history-control'='history-control'; 'history-pinned'='parent-history-control' }
$roles=@('reference','candidate')
foreach ($name in $binaryRoles.Keys) {
    Check ((Exe $name) -ceq (Join-Path $full ('binaries\'+$binaryRoles[$name]+'.exe'))) "Wrong preserved role: $name"
}
foreach ($name in @('base-candidate','base-profile','history-candidate','history-profile')) {
    Check ((Exe $name) -ceq (Join-Path $binaries ($name+'.exe'))) "Wrong king role: $name"
}
$rounds=@(for ($i=0;$i -lt 7;$i++) { [ordered]@{ excludedWarmup=($i -eq 0); referenceMs=10.0; candidateMs=8.0 } })
Check ((Timing-Total $rounds) -eq 60.0) 'Dictionary timing total regression.'
Check ((Median @(1,3,2,4)) -eq 2.5) 'Median regression.'
Check ((2*(4*20+2*10)) -eq 200) 'Exact inventory arithmetic.'
Check ((2*(2*20+32+2*10+4*10)) -eq 264) 'Policy inventory arithmetic.'
Check ((1072+200+264) -eq 1536) 'Combined inventory arithmetic.'
Check ((2*(2*20+4*10)) -eq 160) 'Raw score inventory arithmetic.'
Check ((2*(2*20+2*10)) -eq 120) 'Profile parity inventory arithmetic.'
$tail=$source.Substring($source.IndexOf('# No cargo/build calls occur below.'))
Check ($tail -notmatch '(?m)^\s*(Invoke-Cargo|Build-Variant|&\s*\$cargo)\b') 'Build after timing boundary.'
Check ($source.Contains("name='base'; features='q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,packed-ordering'")) 'Base treatment changed.'
Check ($source.Contains("name='history'; features='q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,q-source-mask,packed-ordering,pvs,quiet-history,movetime-overhead'")) 'History treatment changed.'
Check ($source.Contains('$manifest.normalizedInputs.Count -ne 4 -or $manifest.binaries.Count -ne 5')) 'Prepared count guard changed.'
Check ($source.Contains("$"+'rawScore -ne 160 -or $parity -ne 120')) 'Raw count guard missing.'
Check ($source.Contains("Run-Lab 'compare-policy-king'")) 'Pinned independent king policy missing.'
Check ($source.Contains("Run-Lab 'compare-king'")) 'King disabled preservation missing.'
foreach ($count in @(10,20)) {
    $rows=@(for ($i=0;$i -lt $count;$i++) { [pscustomobject]@{ id="p$i"; score=12; depth=4 } })
    Same-Rows $rows $rows @('id','score','depth'); $assertions++
    $bad=@(for ($i=0;$i -lt $count;$i++) { [pscustomobject]@{ id="p$i"; score=13; depth=4 } })
    $rejected=$false
    try { Same-Rows $rows $bad @('id','score','depth') } catch { $rejected=$true }
    Check $rejected 'Raw score mismatch escaped.'
}
Write-Host "PASS: $assertions king harness preflight assertions; no files or engine processes created."
