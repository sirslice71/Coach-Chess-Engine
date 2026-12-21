$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../pack/history_sprt_helpers.ps1')
function Assert($value,[string]$message){if(-not $value){throw $message}}
foreach($option in @('CaptureHistory','ContinuationHistory','Both')){
 foreach($slow in @($false,$true)){
  $p=Get-HistoryPlan $option $slow
  Assert ($p.Concurrency -eq 8 -and $p.Threads -eq 1 -and $p.Hash -eq 16) 'Resource settings'
  Assert ($p.Cap -eq 2*$p.Pairs) 'Paired game cap'
  Assert ($p.Sprt -match 'model=normalized' -and $p.Sprt -match 'alpha=0.05 beta=0.05') 'SPRT model'
  Assert ($p.Baseline -eq 'CaptureHistory=false;ContinuationHistory=false') 'Baseline isolation'
  Assert ($p.Candidate -notmatch 'Threads=') 'Do not send unsupported Threads'
  Assert ((Get-HistoryPlan $option $slow $true).Candidate -match ';Threads=1$') 'Advertised Threads set to one'
  if($slow){Assert ($p.TC -eq '60+0.6' -and $p.Cap -eq 4000 -and $p.Sprt.StartsWith('elo0=-3 elo1=1 ')) 'Slow policy'}
  else{Assert ($p.TC -eq '8+0.1' -and $p.Cap -eq 30000 -and $p.Sprt.StartsWith('elo0=0 elo1=3 ')) 'Fast policy'}
 }
}
Assert ((Get-HistoryPlan 'CaptureHistory' $false).Candidate -eq 'CaptureHistory=true;ContinuationHistory=false') 'Capture only'
Assert ((Get-HistoryPlan 'ContinuationHistory' $false).Candidate -eq 'CaptureHistory=false;ContinuationHistory=true') 'Continuation only'
Assert ((Get-HistoryPlan 'Both' $false).Candidate -eq 'CaptureHistory=true;ContinuationHistory=true') 'Both'
$processes=@(
 [pscustomobject]@{Name='cargo.exe';ProcessId=1;CommandLine='cargo build'},
 [pscustomobject]@{Name='fastchess.exe';ProcessId=2;CommandLine='fastchess'},
 [pscustomobject]@{Name='coach4-datagen.exe';ProcessId=3;CommandLine='selfplay'},
 [pscustomobject]@{Name='powershell.exe';ProcessId=4;CommandLine='-File run_clocklead_gauntlet.ps1'},
 [pscustomobject]@{Name='python.exe';ProcessId=5;CommandLine='run_tune.py'},
 [pscustomobject]@{Name='powershell.exe';ProcessId=6;CommandLine='run_history_sprt.ps1'},
 [pscustomobject]@{Name='notepad.exe';ProcessId=7;CommandLine='notes'},
 [pscustomobject]@{Name='powershell.exe';ProcessId=8;CommandLine='-File G:\coach4-datagen\coach4\pack\run_finetune_matches.ps1 -SirApproved'},
 [pscustomobject]@{Name='powershell.exe';ProcessId=9;CommandLine='-File G:\coach4-datagen\coach4\pack\run_finetune_test.ps1 -SirApproved'},
 [pscustomobject]@{Name='coach4-trainer.exe';ProcessId=10;CommandLine='coach4-trainer train binpack --id fine-tune'})
Assert (@(Select-HistoryBusy $processes 6).Count -eq 8) 'Busy filter/self exclusion, fine-tune controllers and trainer'
$script:poll=0;$script:sleeps=0
function Get-HistoryBusy {$script:poll++;if($script:poll -lt 3){$processes[0]}}
function Start-Sleep([int]$Seconds){$script:sleeps++}
Wait-HistoryIdle
Assert ($script:poll -eq 3 -and $script:sleeps -eq 2) 'Wait/drain'
$plan=Get-HistoryPlan 'CaptureHistory' $false
$stats="Games: 100, Wins: 40, Losses: 30, Draws: 30, Points: 55.0 (55.00 %)"+[Environment]::NewLine+
 'Elo: 34.86 +/- 50.00, nElo: 40 +/- 55'+[Environment]::NewLine+'Ptnml(0-2): [1, 2, 3, 4, 5]'+[Environment]::NewLine+
 'LLR: 2.94 (-2.94, 2.94) [0.00,3.00]'
Assert ((Read-HistoryResult $stats $plan).Verdict -eq 'STOPPED') 'Rounded LLR cannot accept H1'
$won=Read-HistoryResult ($stats+[Environment]::NewLine+'H1 was accepted') $plan
Assert ($won.Verdict -eq 'PASS' -and $won.Wins -eq 40 -and $won.Draws -eq 30 -and $won.Losses -eq 30) 'WDL/H1'
Assert ((Read-HistoryResult ($stats+[Environment]::NewLine+'H0 was accepted') $plan).Verdict -eq 'REJECT') 'H0'
Assert ((Read-HistoryResult $stats ([pscustomobject]@{Cap=100})).Verdict -eq 'INCONCLUSIVE') 'Cap undecided'
$tmp=Join-Path ([IO.Path]::GetTempPath()) ('history-pack-'+[guid]::NewGuid())
New-Item -ItemType Directory $tmp|Out-Null
try{
 $run=Join-Path $tmp 'passed';New-Item -ItemType Directory $run|Out-Null
 @{Option='CaptureHistory';TC='8+0.1';Verdict='PASS';ExeSha256='exe';NetSha256='net';Sprt=$plan.Sprt}|ConvertTo-Json|
  Set-Content (Join-Path $run 'RESULTS.json')
 Assert ([bool](Find-HistoryPass $tmp 'CaptureHistory' 'exe' 'net')) 'Pass found'
 foreach($wrong in @('ContinuationHistory','Both')){
  $bad=$false;try{Find-HistoryPass $tmp $wrong 'exe' 'net'|Out-Null}catch{$bad=$true};Assert $bad 'Wrong option refused'
 }
 $bad=$false;try{Find-HistoryPass $tmp 'CaptureHistory' 'changed-exe' 'net'|Out-Null}catch{$bad=$true};Assert $bad 'Changed exe refused'
 # Native process with no approval must stop before touching real paths/builds.
 $ps=if($PSVersionTable.PSEdition -eq 'Core'){(Get-Command pwsh).Source}else{(Get-Command powershell.exe).Source}
 $start=New-Object Diagnostics.ProcessStartInfo
 $start.FileName=$ps;$start.Arguments='-NoProfile -ExecutionPolicy Bypass -File "'+(Join-Path $PSScriptRoot '../pack/run_history_sprt.ps1')+'" -Option Both'
 $start.UseShellExecute=$false;$start.CreateNoWindow=$true;$start.RedirectStandardOutput=$true;$start.RedirectStandardError=$true
 $p=[Diagnostics.Process]::Start($start);$null=$p.StandardOutput.ReadToEnd();$err=$p.StandardError.ReadToEnd();$p.WaitForExit()
 Assert ($p.ExitCode -ne 0 -and $err -match 'HOLD') 'Approval gate';$p.Dispose()
 # Existing runner remains responsible for paired starts and exact match dir.
 $runner=Get-Content -Raw (Join-Path $PSScriptRoot '../pack/run_pack.ps1')
 Assert ($runner.Contains('"-games", "2", "-repeat"')) 'Colour-swapped pairs'
 Assert ($runner.Contains('[string]$MatchDirectory = ""')) 'Exact directory parameter'
 # Execute only the runner's argument-builder definitions, never its body.
 $ast=[Management.Automation.Language.Parser]::ParseInput($runner,[ref]$null,[ref]$null)
 foreach($name in @('Get-EngineArgs','Get-MatchArgs')){
  $fn=$ast.Find({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name},$true)
  . ([scriptblock]::Create($fn.Extent.Text))
 }
 $cand='one.exe';$base='one.exe';$CandidateName='ON';$BaselineName='OFF'
 $BaselineNotCoach=$false;$Srand=0;$Book='8moves_v3.pgn'
 foreach($option in @('CaptureHistory','ContinuationHistory','Both')){
  foreach($slow in @($false,$true)){
   $plan=Get-HistoryPlan $option $slow
   $TC=$plan.TC;$Sprt=$plan.Sprt;$CandidateOption=$plan.Candidate;$BaselineOption=$plan.Baseline
   $argsList=@(Get-MatchArgs $plan.Pairs 8 'games.pgn')
   Assert (@($argsList|Where-Object {$_ -eq 'cmd=one.exe'}).Count -eq 2) 'Identical executable'
   Assert ($argsList[$argsList.IndexOf('-rounds')+1] -eq "$($plan.Pairs)") 'Actual game cap arguments'
   Assert ($argsList[$argsList.IndexOf('-concurrency')+1] -eq '8') 'Actual concurrency'
   foreach($required in @("tc=$TC",'option.Hash=16','option.OpeningVariety=false','model=normalized','-repeat')){
    Assert ($required -in $argsList) "Missing argument $required"
   }
  }
 }
 $isolated=Join-Path $tmp 'checkout/coach4/pack';New-Item -ItemType Directory -Force $isolated|Out-Null
 Copy-Item -LiteralPath (Join-Path $PSScriptRoot '../pack/elo_history.ps1') -Destination $isolated
 foreach($id in @('fixture1','fixture2')){
  & (Join-Path $isolated 'elo_history.ps1') -AddRow -Id $id -Kind 'history SPRT' -What 'ON' -Baseline 'OFF' -TC '8+0.1' -Games '100' -Score '55%' -EloText '34.86 +/- 50' -Verdict 'PASS' -Status 'passed (not yet kept)' -Quiet
 }
 Assert (@(Import-Csv (Join-Path $isolated 'history/ELO-HISTORY.csv')).Count -eq 2) 'Append two Elo history records'
 Write-Host 'History pack PASS: plans, options, busy gate, WDL/LLR verdicts, 60s gate and approval. No builds or matches.'
}finally{
 $full=[IO.Path]::GetFullPath($tmp)
 if(-not $full.StartsWith([IO.Path]::GetFullPath([IO.Path]::GetTempPath()))){throw 'Unsafe fixture cleanup'}
 Remove-Item -LiteralPath $full -Recurse -Force
}
