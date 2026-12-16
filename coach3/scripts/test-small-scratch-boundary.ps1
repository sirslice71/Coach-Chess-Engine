param([Parameter(Mandatory=$true)][string]$ReferenceRoot)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$current=(Get-Content -LiteralPath (Join-Path $root 'src\search.rs') -Raw).Replace("`r`n","`n")
$reference=(Get-Content -LiteralPath (Join-Path $ReferenceRoot 'src\search.rs') -Raw).Replace("`r`n","`n")
$a=$reference.IndexOf('fn order_packed(')
$b=$reference.IndexOf('#[cfg(any(feature = "quiet-history", test))]'+"`n"+'fn quiet_history_key',$a)
if ($a -lt 0 -or $b -le $a) { throw 'Pinned full packed sort bounds missing.' }
$body=$reference.Substring($a,$b-$a)
if (-not $current.Contains('#[cfg(not(feature = "packed-small-scratch"))]'+"`n"+$body)) { throw 'Disabled full packed scratch body changed.' }
[ordered]@{ status='PASS'; source='500c60871c3f1d763d17d3f5b2e07ca9cfc1eebc'; originalPackedBodyBytes=[Text.Encoding]::UTF8.GetByteCount($body); scope='Literal disabled full-scratch body; runtime sequence gates still required.' } | ConvertTo-Json
