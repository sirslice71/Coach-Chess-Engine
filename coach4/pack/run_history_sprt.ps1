param(
 [ValidateSet('CaptureHistory','ContinuationHistory','Both')][string]$Option,
 [switch]$SirApproved,[switch]$Slow,[string]$SharedPack='G:\coach4\coach4\pack',
 [string]$BestNetFile='',[string]$Book='',[string]$FastChess=''
)
$ErrorActionPreference='Stop'
if(-not $SirApproved){throw 'HOLD: -SirApproved required; no build or match started'}
if(-not $Option){throw '-Option CaptureHistory, ContinuationHistory or Both required'}
. (Join-Path $PSScriptRoot 'history_sprt_helpers.ps1')
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
if(-not(Test-Path -LiteralPath $SharedPack -PathType Container)){throw "Shared pack missing: $SharedPack"}
$lock=$null
while(-not $lock){
 try{$lock=[IO.File]::Open((Join-Path $SharedPack 'history-sprt.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)}
 catch [IO.IOException]{Write-Host 'Waiting for the other history SPRT controller';Start-Sleep -Seconds 30}
}
Push-Location $repo
try {
 Wait-HistoryIdle
 if(-not $BestNetFile){
  $local=Join-Path $PSScriptRoot 'BEST_NET.txt'
  $BestNetFile=if(Test-Path -LiteralPath $local){$local}else{Join-Path $SharedPack 'BEST_NET.txt'}
 }
 $BestNetFile=(Resolve-Path -LiteralPath $BestNetFile).Path
 $net=(Get-Content -LiteralPath $BestNetFile|Where-Object {$_ -and -not $_.StartsWith('#')}|Select-Object -First 1).Trim().Trim('"')
 if(-not [IO.Path]::IsPathRooted($net)){$net=Join-Path (Split-Path $BestNetFile) $net}
 $net=(Resolve-Path -LiteralPath $net).Path
 $netSha=(Get-FileHash -Algorithm SHA256 -LiteralPath $net).Hash.ToLower()
 $Book=Resolve-HistoryFile $Book @((Join-Path $PSScriptRoot '8moves_v3.pgn'),(Join-Path $SharedPack '8moves_v3.pgn'),'G:\nnue-data\8moves_v3.pgn') '8moves_v3.pgn' $SharedPack
 $FastChess=Resolve-HistoryFile $FastChess @((Join-Path $PSScriptRoot 'fastchess.exe'),(Join-Path $SharedPack 'fastchess.exe')) 'fastchess.exe' $SharedPack
 $tree=(& git rev-parse 'HEAD:coach3').Trim();if($LASTEXITCODE -ne 0){throw 'Cannot identify engine tree'}
 $compiler=(& rustc -vV|Out-String)
 $features='coach3-corrhist,coach3-king-safety,coach4-nnue-embed'
 $identity="$tree|$netSha|$features|x86-64-v3|$compiler"
 $hash=[Security.Cryptography.SHA256]::Create()
 try{$key=([BitConverter]::ToString($hash.ComputeHash([Text.Encoding]::UTF8.GetBytes($identity)))).Replace('-','').ToLower()}finally{$hash.Dispose()}
 $cache=Join-Path $PSScriptRoot ("build\history-"+$key)
 $exe=Join-Path $cache 'coach4-history.exe';$manifest=Join-Path $cache 'BUILD.json';$snapshot=Join-Path $cache 'net.bin'
 $valid=$false
 if((Test-Path -LiteralPath $exe) -and (Test-Path -LiteralPath $manifest) -and (Test-Path -LiteralPath $snapshot)){
  $saved=Get-Content -Raw -LiteralPath $manifest|ConvertFrom-Json
  $valid=$saved.Identity -eq $identity -and $saved.ExeSha256 -eq (Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash.ToLower() -and
   (Get-FileHash -Algorithm SHA256 -LiteralPath $snapshot).Hash.ToLower() -eq $netSha
 }
 if(-not $valid){
  Wait-HistoryIdle
  New-Item -ItemType Directory -Force -Path $cache|Out-Null
  Copy-Item -LiteralPath $net -Destination $snapshot -Force
  if((Get-FileHash -Algorithm SHA256 -LiteralPath $snapshot).Hash.ToLower() -ne $netSha){throw 'Net changed while snapshotting'}
  $flags=$env:RUSTFLAGS;$evalFile=$env:COACH4_EVALFILE
  try{
   $env:RUSTFLAGS='-C target-cpu=x86-64-v3';$env:COACH4_EVALFILE=$snapshot
   & cargo build --release --locked --manifest-path coach3/Cargo.toml --no-default-features --features $features --bin coach2-uci --target-dir (Join-Path $cache 'target')
   if($LASTEXITCODE -ne 0){throw 'History engine build failed'}
  }finally{$env:RUSTFLAGS=$flags;$env:COACH4_EVALFILE=$evalFile}
  Copy-Item -LiteralPath (Join-Path $cache 'target\release\coach2-uci.exe') -Destination $exe -Force
  @{Identity=$identity;SourceTree=$tree;Features=$features;NetSha256=$netSha;Pgo=$false;
   ExeSha256=(Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash.ToLower()}|ConvertTo-Json|Set-Content -LiteralPath $manifest
 }
 $exeSha=(Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash.ToLower()
 $payload=(@('uci','setoption name EvalFile value <embedded>','isready','quit','') -join [char]10)
 $probe=$payload|& $exe 2>&1|Out-String
 if($LASTEXITCODE -ne 0 -or $probe -notmatch 'EvalFile <embedded> loaded:'){throw 'Embedded best net failed UCI probe'}
 foreach($name in @('CaptureHistory','ContinuationHistory')){
  if($probe -notmatch ("option name "+$name+" type check default false")){throw "Engine lacks default-off $name"}
 }
 $plan=Get-HistoryPlan $Option ([bool]$Slow) ($probe -match 'option name Threads type spin')
 Write-Host "BEST_NET: $BestNetFile -> $net; SHA-256 $netSha"
 Write-Host "Engine: $exe; SHA-256 $exeSha (same exe for both players)"
 Write-Host 'Threads: 1 (native single-thread engine; send Threads=1 only when advertised)'
 $root=Join-Path $PSScriptRoot 'matches'
 $pass=if($Slow){Find-HistoryPass $root $Option $exeSha $netSha}else{''}
 Wait-HistoryIdle
 $stamp=Get-Date -Format 'yyyyMMdd-HHmmss-fff'
 $tag="history-"+$Option.ToLower()+"-"+$stamp
 $out=Join-Path $root $tag
 if(Test-Path -LiteralPath $out){throw 'Match directory exists; never overwrite'}
 $opts=@{TC=$plan.TC;CandidateExe=$exe;BaselineExe=$exe;CandidateName=($tag+'-on');BaselineName='history-off';
  CandidateOption=$plan.Candidate;BaselineOption=$plan.Baseline;Tag=$tag;MatchDirectory=$out;
  Concurrency=8;Pairs=$plan.Pairs;Sprt=$plan.Sprt;FastChess=$FastChess;Book=$Book;Unattended=$true}
 # No extra two-game smoke: all played games count toward the SPRT cap.
 try{& (Join-Path $PSScriptRoot 'run_pack.ps1') @opts}
 finally{
  $log=Join-Path $out 'match.log'
  if(Test-Path -LiteralPath $log){
   $result=Read-HistoryResult (Get-Content -Raw -LiteralPath $log) $plan
   $record=@{Option=$Option;TC=$plan.TC;Sprt=$plan.Sprt;ExeSha256=$exeSha;NetSha256=$netSha;
    Threads=1;Hash=16;Concurrency=8;Book=$Book;BookSha256=(Get-FileHash -Algorithm SHA256 -LiteralPath $Book).Hash.ToLower();
    SourceTree=$tree;Passed8s=$pass;Pgn=(Join-Path $out 'games.pgn')}
   foreach($property in $result.PSObject.Properties){$record[$property.Name]=$property.Value}
   $record|ConvertTo-Json -Depth 5|Set-Content -LiteralPath (Join-Path $out 'RESULTS.json')
   @("History SPRT: $Option ON vs OFF at $($plan.TC)","W/D/L: $($result.Wins)/$($result.Draws)/$($result.Losses), games $($result.Games)",
    "Score: $($result.Score)%",$result.Elo,$result.LLR,$result.Pentanomial,"Verdict: $($result.Verdict)",
    "SPRT: $($plan.Sprt)","Exe SHA-256: $exeSha","Net SHA-256: $netSha",'Threads 1; Hash 16; concurrency 8',
    "PGN: $($record.Pgn)")|Set-Content -LiteralPath (Join-Path $out 'RESULTS.txt')
   Get-Content -LiteralPath (Join-Path $out 'RESULTS.txt')|ForEach-Object {Write-Host $_}
   $status=switch($result.Verdict){'PASS'{'passed (not yet kept)'} 'REJECT'{'dropped'} default{'undecided'}}
   foreach($history in (@((Join-Path $PSScriptRoot 'history'),(Join-Path $SharedPack 'history'))|Select-Object -Unique)){
    $entry=@{AddRow=$true;Id=$tag;HistoryDir=$history;Kind=("history SPRT: "+$Option);What=($Option+' ON');Baseline='same exe, both OFF';
      TC=$plan.TC;Games="$($result.Games)";Score="$($result.Score)%";EloText=$result.Elo;Verdict=$result.Verdict;Status=$status;
      Note=($result.LLR+'; '+$out);Quiet=$true}
    & (Join-Path $PSScriptRoot 'elo_history.ps1') @entry
   }
  }
 }
}finally{Pop-Location;$lock.Dispose()}
