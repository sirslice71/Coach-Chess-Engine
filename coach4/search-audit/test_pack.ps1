$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../pack/search_option_helpers.ps1')
function Assert-Pack($value,[string]$message){if(-not $value){throw $message}}
$names=@('ImprovingLMR','ImprovingLMRBoth','ImprovingMargins','IIR','ProbCut','MultiCut','PVReductionGuard','QuietPruningGuard')
foreach($name in $names){
 foreach($slow in @($false,$true)){
  $p=Get-SearchPlan $name $slow $true
  Assert-Pack (($p.Candidate -split ';'|Where-Object {$_ -like '*=true'}).Count -eq 1) 'Exactly one experimental option on'
  Assert-Pack ($p.Candidate -match ($name+'=true')) 'Requested option enabled'
  Assert-Pack ($p.Baseline -notmatch '=true') 'All baseline options off'
  Assert-Pack ($p.Baseline -match 'Threads=1') 'Threads only when advertised'
  Assert-Pack ($p.Pairs*2 -eq $p.Cap) 'Paired caps'
  Assert-Pack ($p.Sprt -match 'model=normalized') 'Normalized pentanomial SPRT'
 }
}
Assert-Pack ((Get-SearchPlan ProbCut $false).TC -eq '8+0.1') 'Fast clock'
Assert-Pack ((Get-SearchPlan ProbCut $true).TC -eq '60+0.6') 'Slow clock'
Assert-Pack ((Get-SearchPlan ProbCut $false).Baseline -notmatch 'Threads') 'No unsupported Threads option'
Assert-Pack (Test-SearchAdvance ([pscustomobject]@{Verdict='PASS';Games=200;LLR='LLR: 2.95'})) 'H1 advances'
foreach($n in @(-0.01,0,0.1)){
 $r=[pscustomobject]@{Verdict='INCONCLUSIVE';Games=30000;LLR=('LLR: '+$n.ToString([Globalization.CultureInfo]::InvariantCulture))}
 Assert-Pack ((Test-SearchAdvance $r) -eq ($n -ge 0)) 'Cap LLR rule'
}
foreach($v in @('REJECT','STOPPED')){
 Assert-Pack (-not(Test-SearchAdvance ([pscustomobject]@{Verdict=$v;Games=30000;LLR='LLR: 1'}))) 'No reject/interrupted advance'
}
$text="Games: 20, Wins: 12, Losses: 4, Draws: 4, Points: 14.0 (70.0%)`nElo: 100 +/- 90`nLLR: 2.96 (100%)`nPtnml(0-2): [0, 1, 2, 3, 4]`nH1 was accepted"
$r=Read-HistoryResult $text (Get-SearchPlan ProbCut $false)
Assert-Pack ($r.Wins -eq 12 -and $r.Draws -eq 4 -and $r.Losses -eq 4 -and $r.Verdict -eq 'PASS') 'Fastchess result parser'
$script=Join-Path $PSScriptRoot '../pack/run_search_option_sprt.ps1'
foreach($name in $names){
 try{& $script -Option $name;throw 'Missing approval was accepted'}catch{
  Assert-Pack ($_.Exception.Message -like 'HOLD:*') 'Every allowed name refuses before filesystem or process work without approval'
 }
}
$files=@(Get-ChildItem (Join-Path $PSScriptRoot '../pack') -Filter *.ps1 -File)
foreach($file in $files){
 $t=$null;$e=$null;[void][Management.Automation.Language.Parser]::ParseFile($file.FullName,[ref]$t,[ref]$e)
 Assert-Pack ($e.Count -eq 0) ("Parse "+$file.Name)
}
Write-Host 'Search pack PASS: plans, caps, individual toggles, 60s qualification, approval, parsing. No build or match.'

