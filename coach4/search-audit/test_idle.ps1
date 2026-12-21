$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../pack/search_option_helpers.ps1')
function Assert-Idle($value,[string]$message){if(-not $value){throw $message}}

# All night-line exclusions, for any process command line, plus self-play and fine-tune controllers.
$id=100
foreach($name in @('fastchess','cargo','rustc','coach4-trainer','coach4-datagen','coach4-spsa','loss_miner')){
 $p=[pscustomobject]@{Name=($name+'.exe');ProcessId=$id;CommandLine=''}
 Assert-Idle (@(Select-HistoryBusy @($p) 99).Count -eq 1) "Busy process $name"
 $id++
}
foreach($file in @('run_clocklead_gauntlet.ps1','run_pack.ps1','run_nnue_pack.ps1','run_net_vs_net.ps1',
 'run_calibration.ps1','run_tune_check.ps1','run_search_tune.ps1','run_loss_mining.ps1','overnight.ps1',
 'verify.py','make_release.py','build_pgo.py','training_totals.py','RELABEL_FINETUNE_LATEST.cmd',
 'run_datagen.ps1','run_finetune_test.ps1','run_finetune_matches.ps1')){
 $p=[pscustomobject]@{Name='unusual-host.exe';ProcessId=$id;CommandLine=('host "G:\work with spaces\'+$file+'"')}
 Assert-Idle (@(Select-HistoryBusy @($p) 99).Count -eq 1) "Busy command $file"
 Assert-Idle (@(Select-HistoryBusy @($p) $id).Count -eq 0) "Own PID $file"
 $id++
}
Assert-Idle (@(Select-HistoryBusy @([pscustomobject]@{Name='notepad.exe';ProcessId=1;CommandLine='notes.txt'}) 99).Count -eq 0) 'Unrelated process'

# Fake monotonic time: a second busy interval must discard the first idle stretch.
$script:seconds=0;$script:reports=@();$script:sleeps=0
function Get-HistorySeconds {$script:seconds}
function Get-HistoryBusy {
 if($script:seconds -lt 10 -or ($script:seconds -ge 100 -and $script:seconds -lt 110)){
  [pscustomobject]@{Name='cargo.exe';ProcessId=123;CommandLine='cargo build'}
 }
}
function Start-Sleep([int]$Seconds){$script:seconds+=$Seconds;$script:sleeps++}
function Write-Host([string]$Object){$script:reports+=@([pscustomobject]@{At=$script:seconds;Message=$Object})}
Wait-HistoryIdle
Assert-Idle ($script:seconds -eq 290) 'Busy interruption resets the full 180-second window'
Assert-Idle (($script:reports.At -join ',') -eq '0,60,120,180,240') 'Report only once a minute'
Assert-Idle ($script:reports[0].Message -match 'cargo.exe PID 123: cargo build') 'Show blocking process and command'
Assert-Idle ($script:reports[2].Message -match '10/180') 'Show reset idle progress'
$script:reports=@();$before=$script:seconds
Wait-HistoryIdle
Assert-Idle (($script:seconds-$before) -eq 180) 'Separate post-build gate needs a new idle window'
Assert-Idle ($script:reports.Count -eq 3) 'Idle countdown reports once a minute'
Remove-Item Function:\Write-Host
Remove-Item Function:\Start-Sleep

# Restore real helper definitions, then replace only the wait with a synthetic promotion.
. (Join-Path $PSScriptRoot '../pack/search_option_helpers.ps1')
$tmp=Join-Path ([IO.Path]::GetTempPath()) ('history-idle-'+[guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp|Out-Null
try{
 $pointer=Join-Path $tmp 'BEST_NET.txt'
 Set-Content -LiteralPath (Join-Path $tmp 'a.bin') -Value 'synthetic net A'
 Set-Content -LiteralPath (Join-Path $tmp 'b.bin') -Value 'synthetic net B'
 Set-Content -LiteralPath $pointer -Value 'a.bin'
 $a=Read-HistoryBestNet $pointer
 Set-Content -LiteralPath $pointer -Value 'b.bin'
 $b=Read-HistoryBestNet $pointer
 Assert-Idle ($a.Sha256 -ne $b.Sha256 -and $b.Path -eq (Join-Path $tmp 'b.bin')) 'Read pointer anew and resolve beside it'
 Set-Content -LiteralPath $pointer -Value 'a.bin'
 $script:gates=0;$script:prepared=@()
 function Wait-HistoryIdle {
  $script:gates++
  if($script:gates -eq 2){Set-Content -LiteralPath $pointer -Value 'b.bin'}
 }
 $ready=Get-HistoryReadyEngine $pointer {
  param($selected)
  $script:prepared+=@($selected.Sha256)
  [pscustomobject]@{NetSha256=$selected.Sha256}
 }
 Assert-Idle ($script:gates -eq 4) 'Gate before preparation and before match on both attempts'
 Assert-Idle (($script:prepared -join ',') -eq ($a.Sha256+','+$b.Sha256)) 'Reprepare after promotion while queued'
 Assert-Idle ($ready.Net.Sha256 -eq $b.Sha256 -and $ready.Engine.NetSha256 -eq $b.Sha256) 'Ready engine and match-start net agree'
 $script:gates=0;$script:prepared=@()
 $ready=Get-HistoryReadyEngine $pointer {
  param($selected)
  $script:prepared+=@($selected.Sha256)
  [pscustomobject]@{NetSha256=$selected.Sha256}
 }
 Assert-Idle ($script:gates -eq 2 -and $script:prepared.Count -eq 1) 'Stable net prepares once with two gates'
 $tokens=$null;$errors=$null
 $ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../pack/run_search_option_sprt.ps1'),[ref]$tokens,[ref]$errors)
 Assert-Idle ($errors.Count -eq 0) 'Launcher parses'
 $commands=@($ast.FindAll({param($n) $n -is [Management.Automation.Language.CommandAst]},$true))
 Assert-Idle (@($commands|Where-Object {$_.GetCommandName() -eq 'Get-HistoryReadyEngine'}).Count -eq 1) 'Launcher uses checked preparation loop'
 Assert-Idle (@($commands|Where-Object {$_.GetCommandName() -eq 'Wait-HistoryIdle'}).Count -eq 0) 'No stale extra queue wait after final net read'
 # Execute the launcher's actual callback statement with a fake builder. A
 # variable named $prepare collides with the helper's $Prepare parameter.
 $readyStatement=$ast.Find({param($n)
  $n -is [Management.Automation.Language.AssignmentStatementAst] -and $n.Left.Extent.Text -eq '$ready'
 },$true)
 Assert-Idle ($readyStatement.Extent.Text -match '& \$buildSearchEngine \$selected') 'Distinct builder name prevents dynamic-scope recursion'
 $slow=$false;$fastIdentity=$null;$script:buildCalls=0;$script:gates=0;$BestNetFile=$pointer
 $buildSearchEngine={param($selected)
  $script:buildCalls++
  [pscustomobject]@{NetSha256=$selected.Sha256}
 }
 Invoke-Expression $readyStatement.Extent.Text
 Assert-Idle ($script:buildCalls -eq 1 -and $script:gates -eq 2) 'Actual launcher callback builds once between two gates'
 Assert-Idle ($ready.Engine.NetSha256 -eq $b.Sha256) 'Actual callback uses match-start net'
 $slow=$true;$fastIdentity=@{Net=$a.Sha256};$script:buildCalls=0;$script:gates=0
 try{Invoke-Expression $readyStatement.Extent.Text;throw 'Changed net accepted for slow stage'}catch{
  Assert-Idle ($_.Exception.Message -like 'BEST_NET changed since*') 'Slow stage rejects stale fast qualification'
 }
 Assert-Idle ($script:buildCalls -eq 0 -and $script:gates -eq 1) 'Changed net refused before build or match'
 Write-Host 'Search idle PASS: all busy patterns, 180-second reset, 60-second reports, two gates and promotion after queue. No build or match.'
}finally{
 $full=[IO.Path]::GetFullPath($tmp)
 if(-not $full.StartsWith([IO.Path]::GetFullPath([IO.Path]::GetTempPath()))){throw 'Unsafe fixture cleanup'}
 Remove-Item -LiteralPath $full -Recurse -Force
}

