param([Parameter(Mandatory=$true)][string]$ReferenceRoot)
$ErrorActionPreference = 'Stop'
$root=Split-Path -Parent $PSScriptRoot
$current=(Get-Content -LiteralPath (Join-Path $root 'src\search.rs') -Raw).Replace("`r`n","`n")
$reference=(Get-Content -LiteralPath (Join-Path $ReferenceRoot 'src\search.rs') -Raw).Replace("`r`n","`n")
$start=$reference.IndexOf('    fn quiescence(')
$end=$reference.IndexOf("`n}`n`n#[cfg(feature = `"reference-ordering`")]",$start)
if ($start -lt 0 -or $end -le $start) { throw 'Frozen reference function bounds missing.' }
$body=$reference.Substring($start,$end-$start)
$prefix='    #[cfg(not(feature = "q-legal-probe"))]' + "`n"
if (-not $current.Contains($prefix+$body)) { throw 'Ordinary production quiescence differs from frozen reference.' }
$probeGate='    #[cfg(any(feature = "q-legal-probe", test))]' + "`n"
foreach ($name in @('q_legal_probe','generate_q_tactical','quiescence_impl')) {
    if (-not $current.Contains($probeGate+'    fn '+$name)) { throw "Experimental function lacks compile-time boundary: $name" }
}
$layout={
    param($text)
    $a=$text.IndexOf('pub struct SearchProfile {')
    $b=$text.IndexOf("`n}",$a)
    if ($a -lt 0 -or $b -le $a) { throw 'Profile layout bounds missing.' }
    $text.Substring($a,$b+2-$a)
}
if ((& $layout $current) -cne (& $layout $reference)) { throw 'Ordinary profiling layout changed.' }
$evalStart=$reference.IndexOf('    fn static_eval(')
$evalEnd=$reference.IndexOf('    fn order(',$evalStart)
if ($evalStart -lt 0 -or $evalEnd -le $evalStart) { throw 'Frozen static evaluator bounds missing.' }
$evalBody=$reference.Substring($evalStart,$evalEnd-$evalStart)
$evalPrefix='    #[cfg(not(feature = "static-eval-cache"))]' + "`n"
if (-not $current.Contains($evalPrefix+$evalBody)) { throw 'Disabled static evaluator differs from frozen reference.' }
[ordered]@{ result='PASS'; frozenFunctionBytes=[Text.Encoding]::UTF8.GetByteCount($body); profileLayout='identical'; scope='Literal frozen-body and compile-boundary guard; runtime gates still required.' } | ConvertTo-Json
