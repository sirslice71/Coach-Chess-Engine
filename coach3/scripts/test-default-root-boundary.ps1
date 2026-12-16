param([Parameter(Mandatory=$true)][string]$ReferenceRoot)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$current=(Get-Content -LiteralPath (Join-Path $root 'src\search.rs') -Raw).Replace("`r`n","`n")
$reference=(Get-Content -LiteralPath (Join-Path $ReferenceRoot 'src\search.rs') -Raw).Replace("`r`n","`n")
$start=$reference.IndexOf('    fn search_selected<')
$end=$reference.IndexOf('    fn visit(',$start)
$optIn=$reference.IndexOf('    #[cfg(feature = "aspiration")]'+ "`n" +'    fn search_selected<',$start)
if ($optIn -gt $start -and $optIn -lt $end) { $end=$optIn }
if ($start -lt 0 -or $end -le $start) { throw 'Pinned root method bounds missing.' }
$body=$reference.Substring($start,$end-$start)
$prefix='    #[cfg(not(feature = "aspiration"))]' + "`n"
if (-not $current.Contains($prefix+$body)) { throw 'Disabled root search differs from pinned production.' }
$cargo=(Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Raw).Replace("`r`n","`n")
if ($cargo -notmatch '(?m)^default = \[\]$' -or $cargo -notmatch '(?m)^version = "3\.0\.0-dev\.1"$') { throw 'Defaults or version changed.' }
[ordered]@{ result='PASS'; source='29ce0297a7016b3366e5dcb956cc400beb59721e'; disabledRootBytes=[Text.Encoding]::UTF8.GetByteCount($body); scope='Literal root-body guard; runtime and policy gates still required.' } | ConvertTo-Json
