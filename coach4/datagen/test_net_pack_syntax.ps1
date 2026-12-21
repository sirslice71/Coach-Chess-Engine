$ErrorActionPreference='Stop'
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$path=Join-Path $repo 'coach4/pack/run_net_vs_net.ps1'
$tokens=$null;$errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile($path,[ref]$tokens,[ref]$errors)
if($errors.Count){throw ($errors|Out-String)}
$commands=@($ast.FindAll({param($n) $n -is [Management.Automation.Language.CommandAst]},$true))
$pack=@($commands|Where-Object {$_.CommandElements[0].Extent.Text -like '*Join-Path $here "run_pack.ps1"*'})
if($pack.Count -ne 1){throw "Expected exactly one pack invocation, got $($pack.Count)"}
$unattended=@($pack[0].CommandElements|Where-Object {$_ -is [Management.Automation.Language.CommandParameterAst] -and $_.ParameterName -eq 'Unattended'})
if($unattended.Count -ne 1 -or $unattended[0].Argument.Extent.Text -ne '$Unattended'){throw 'Unattended pass-through missing'}
$promotions=@($commands|Where-Object {$_.GetCommandName() -eq 'Set-Best'})
if($promotions.Count -ne 2){throw 'Expected initial-best and post-match promotion paths only'}
foreach($command in $promotions){
 $node=$command.Parent;$guard=$false
 while($node){
  if($node -is [Management.Automation.Language.IfStatementAst]){
   foreach($clause in $node.Clauses){
    if($clause.Item1.Extent.Text.Contains('-not $NoPromote')){$guard=$true}
   }
  }
  $node=$node.Parent
 }
 if(-not $guard){throw 'A promotion path lost its NoPromote guard'}
}
$patterns=@($ast.FindAll({param($n) $n -is [Management.Automation.Language.StringConstantExpressionAst] -and $n.Value -eq '^[a-zA-Z0-9_-]+$'},$true))
if($patterns.Count -ne 1){throw 'Expected one complete tag validation regex'}
foreach($tag in @('net_abc_vs_def','ft-q1536-self3-v1','A09_-')){
 if($tag -notmatch $patterns[0].Value){throw 'Valid tag rejected'}
}
foreach($tag in @('','../bad','bad tag','x;command','x/y')){
 if($tag -match $patterns[0].Value){throw 'Unsafe tag accepted'}
}
# A real syntax error in any selected directory must trip the broad gate.
$tmp=Join-Path ([IO.Path]::GetTempPath()) ('coach-pack-parse-'+[guid]::NewGuid())
New-Item -ItemType Directory -Force (Join-Path $tmp 'coach4/pack'),(Join-Path $tmp 'dashboard'),(Join-Path $tmp 'coach4/dashboard')|Out-Null
try{
 foreach($relative in @('coach4/pack','dashboard','coach4/dashboard')){
  Set-Content -LiteralPath (Join-Path (Join-Path $tmp $relative) 'valid.ps1') -Value "throw 'MUST NOT EXECUTE'"
 }
 & (Join-Path $PSScriptRoot 'check_pack_syntax.ps1') -Root $tmp
 foreach($relative in @('coach4/pack','dashboard','coach4/dashboard')){
  $bad=Join-Path (Join-Path $tmp $relative) 'broken.ps1'
  Set-Content -LiteralPath $bad -Value 'if ('
  $failed=$false
  try{& (Join-Path $PSScriptRoot 'check_pack_syntax.ps1') -Root $tmp}catch{$failed=$true}
  if(-not $failed){throw "Parser gate missed $relative"}
  Remove-Item -LiteralPath $bad
 }
 Write-Host 'PASS: single pack block, Unattended, both NoPromote guards, tag validation and parser failure fixtures.'
}finally{
 $full=[IO.Path]::GetFullPath($tmp)
 if(-not $full.StartsWith([IO.Path]::GetFullPath([IO.Path]::GetTempPath()))){throw 'Unsafe fixture cleanup'}
 Remove-Item -LiteralPath $full -Recurse -Force
}
