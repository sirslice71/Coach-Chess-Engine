param([Parameter(Mandatory=$true)][string]$ReferenceRoot)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$current=(Get-Content -LiteralPath (Join-Path $root 'src\search.rs') -Raw).Replace("`r`n","`n")
$reference=(Get-Content -LiteralPath (Join-Path $ReferenceRoot 'src\search.rs') -Raw).Replace("`r`n","`n")
$a=$reference.IndexOf('    fn q_tactical_sources(')
$b=$reference.IndexOf('    #[cfg(any(feature = "q-source-mask", test))]'+"`n"+'    fn generate_q_tactical_sourced',$a)
if ($a -lt 0 -or $b -le $a) { throw 'Pinned pawn-loop source bounds missing.' }
$body=$reference.Substring($a,$b-$a)
if (-not $current.Contains('    #[cfg(not(feature = "q-pawn-source"))]'+"`n"+$body)) { throw 'Disabled geometric source-mask body changed.' }
[ordered]@{ status='PASS'; source='4347da81958cfaab626491d8bd9559750e340fc1'; originalSourceBodyBytes=[Text.Encoding]::UTF8.GetByteCount($body); scope='Literal disabled per-pawn source body; exact bit/sequence/runtime oracles still required.' } | ConvertTo-Json
