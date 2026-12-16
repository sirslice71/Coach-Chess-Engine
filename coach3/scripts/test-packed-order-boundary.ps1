param([Parameter(Mandatory=$true)][string]$ReferenceRoot)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$current=(Get-Content -LiteralPath (Join-Path $root 'src\search.rs') -Raw).Replace("`r`n","`n")
$reference=(Get-Content -LiteralPath (Join-Path $ReferenceRoot 'src\search.rs') -Raw).Replace("`r`n","`n")
$gate='#[cfg(not(feature = "reference-ordering"))]'
$replacement='#[cfg(all(not(feature = "reference-ordering"), not(feature = "packed-ordering")))]'
$a=$reference.IndexOf($gate+"`n"+'fn order_moves(')
$b=$reference.IndexOf('#[cfg(any(feature = "quiet-history", test))]'+"`n"+'fn quiet_history_key',$a)
if ($a -lt 0 -or $b -le $a) { throw 'Original ordinary ordering bounds missing.' }
$ordinary=$reference.Substring($a,$b-$a).Replace($gate,$replacement)
if (-not $current.Contains($ordinary)) { throw 'Disabled ordinary ordering changed.' }
$a=$reference.IndexOf('fn order_moves_with_history(')
$b=$reference.IndexOf("`n"+'fn ordering_key(',$a)
if ($a -lt 0 -or $b -le $a) { throw 'Original history ordering bounds missing.' }
$history=$reference.Substring($a,$b-$a)
$a=$history.IndexOf('    '+$gate)
if ($a -lt 0) { throw 'Original disabled history branch missing.' }
$history=$history.Substring($a).Replace($gate,$replacement)
if (-not $current.Contains($history)) { throw 'Disabled history sorting block changed.' }
$a=$reference.IndexOf('fn ordering_key(')
$b=$reference.IndexOf('fn next_context(',$a)
if ($a -lt 0 -or $b -le $a -or -not $current.Contains($reference.Substring($a,$b-$a))) { throw 'Shared priority/value formulas changed.' }
[ordered]@{ status='PASS'; ordinaryBodyBytes=[Text.Encoding]::UTF8.GetByteCount($ordinary); historyBlockBytes=[Text.Encoding]::UTF8.GetByteCount($history); scope='Literal disabled sort bodies and shared priority formulas; direct sequence/runtime checks still required.' } | ConvertTo-Json
