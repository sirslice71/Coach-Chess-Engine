param(
 [ValidateSet('ImprovingLMR','ImprovingLMRBoth','ImprovingMargins','IIR','ProbCut','MultiCut','PVReductionGuard','QuietPruningGuard')][string]$Option,
 [switch]$SirApproved,[string]$SharedPack='G:\coach4\coach4\pack',
 [string]$BestNetFile='G:\coach4\coach4\pack\BEST_NET.txt',[string]$Book='',[string]$FastChess=''
)
$ErrorActionPreference='Stop'
if(-not $SirApproved){throw 'HOLD: -SirApproved required; no build or match started'}
if(-not $Option){throw '-Option is required'}
. (Join-Path $PSScriptRoot 'search_option_helpers.ps1')
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
if(-not(Test-Path -LiteralPath $SharedPack -PathType Container)){throw "Shared pack missing: $SharedPack"}
$lock=$null
while(-not $lock){
 try{$lock=[IO.File]::Open((Join-Path $SharedPack 'history-sprt.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)}
 catch [IO.IOException]{Write-Host 'Waiting for the other history/search SPRT controller';Start-Sleep -Seconds 60}
}
Push-Location $repo
try {
 $BestNetFile=(Resolve-Path -LiteralPath $BestNetFile).Path
 $Book=Resolve-HistoryFile $Book @((Join-Path $PSScriptRoot '8moves_v3.pgn'),(Join-Path $SharedPack '8moves_v3.pgn'),'G:\nnue-data\8moves_v3.pgn') '8moves_v3.pgn' $SharedPack
 $FastChess=Resolve-HistoryFile $FastChess @((Join-Path $PSScriptRoot 'fastchess.exe'),(Join-Path $SharedPack 'fastchess.exe')) 'fastchess.exe' $SharedPack
 $stamp=Get-Date -Format 'yyyyMMdd-HHmmss-fff'
 $session=Join-Path (Join-Path $PSScriptRoot 'matches') ("search-option-"+$Option.ToLower()+"-"+$stamp)
 if(Test-Path -LiteralPath $session){throw 'Match directory exists; never overwrite'}
 $fastIdentity=$null
 foreach($slow in @($false,$true)){
  $buildSearchEngine={
 param($selected)
 $net=$selected.Path;$netSha=$selected.Sha256
 $tree=(& git rev-parse 'HEAD:coach3').Trim();if($LASTEXITCODE -ne 0){throw 'Cannot identify engine tree'}
 $compiler=(& rustc -vV|Out-String)
 $features='coach3-corrhist,coach3-king-safety,coach4-nnue-embed'
 $identity="$tree|$netSha|$features|x86-64-v3|$compiler"
 $hash=[Security.Cryptography.SHA256]::Create()
 try{$key=([BitConverter]::ToString($hash.ComputeHash([Text.Encoding]::UTF8.GetBytes($identity)))).Replace('-','').ToLower()}finally{$hash.Dispose()}
 $cache=Join-Path $PSScriptRoot ("build\search-option-"+$key)
 $exe=Join-Path $cache 'coach4-search-options.exe';$manifest=Join-Path $cache 'BUILD.json';$snapshot=Join-Path $cache 'net.bin'
 $valid=$false
 if((Test-Path -LiteralPath $exe) -and (Test-Path -LiteralPath $manifest) -and (Test-Path -LiteralPath $snapshot)){
  $saved=Get-Content -Raw -LiteralPath $manifest|ConvertFrom-Json
  $valid=$saved.Identity -eq $identity -and $saved.ExeSha256 -eq (Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash.ToLower() -and
   (Get-FileHash -Algorithm SHA256 -LiteralPath $snapshot).Hash.ToLower() -eq $netSha
 }
 if(-not $valid){
  New-Item -ItemType Directory -Force -Path $cache|Out-Null
  Copy-Item -LiteralPath $net -Destination $snapshot -Force
  if((Get-FileHash -Algorithm SHA256 -LiteralPath $snapshot).Hash.ToLower() -ne $netSha){throw 'Net changed while snapshotting'}
  $flags=$env:RUSTFLAGS;$evalFile=$env:COACH4_EVALFILE
  try{
   $env:RUSTFLAGS='-C target-cpu=x86-64-v3';$env:COACH4_EVALFILE=$snapshot
   & cargo build --release --locked --manifest-path coach3/Cargo.toml --no-default-features --features $features --bin coach2-uci --target-dir (Join-Path $cache 'target') | Out-Host
   if($LASTEXITCODE -ne 0){throw 'Search option engine build failed'}
  }finally{$env:RUSTFLAGS=$flags;$env:COACH4_EVALFILE=$evalFile}
  Copy-Item -LiteralPath (Join-Path $cache 'target\release\coach2-uci.exe') -Destination $exe -Force
  @{Identity=$identity;SourceTree=$tree;Features=$features;NetSha256=$netSha;Pgo=$false;
   ExeSha256=(Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash.ToLower()}|ConvertTo-Json|Set-Content -LiteralPath $manifest
 }
 $exeSha=(Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash.ToLower()
 $payload=(@('uci','setoption name EvalFile value <embedded>','isready','quit','') -join [char]10)
 $probe=$payload|& $exe 2>&1|Out-String
 if($LASTEXITCODE -ne 0 -or $probe -notmatch 'EvalFile <embedded> loaded:'){throw 'Embedded best net failed UCI probe'}
 foreach($name in @('ImprovingLMR','ImprovingLMRBoth','ImprovingMargins','IIR','ProbCut','MultiCut','PVReductionGuard','QuietPruningGuard')){
  if($probe -notmatch ("option name "+$name+" type check default false")){throw "Engine lacks default-off $name"}
 }
 [pscustomobject]@{Exe=$exe;ExeSha256=$exeSha;Probe=$probe;SourceTree=$tree}
  }
  $ready=Get-HistoryReadyEngine $BestNetFile {
   param($selected)
   if($slow -and $selected.Sha256 -ne $fastIdentity.Net){throw 'BEST_NET changed since the fast qualification; restart this launcher to qualify the current net'}
   & $buildSearchEngine $selected
  }
  $net=$ready.Net.Path;$netSha=$ready.Net.Sha256
  $exe=$ready.Engine.Exe;$exeSha=$ready.Engine.ExeSha256
  if($slow -and $exeSha -ne $fastIdentity.Exe){throw 'Engine changed since the fast qualification'}
  $plan=Get-SearchPlan $Option $slow ($ready.Engine.Probe -match 'option name Threads type spin')
  Write-Host "BEST_NET at match start: $BestNetFile -> $net; SHA-256 $netSha"
  Write-Host "Engine: $exe; SHA-256 $exeSha; native single thread, Hash 16, concurrency 8"
  $tag=if($slow){'slow'}else{'fast'}
  $tcTag=$plan.TC.Replace('+','p').Replace('.','')
  $out=Join-Path $session ($tag+'_'+$tcTag)
  $opts=@{TC=$plan.TC;CandidateExe=$exe;BaselineExe=$exe;CandidateName=($Option+'-on');BaselineName='search-options-off';
   CandidateOption=$plan.Candidate;BaselineOption=$plan.Baseline;Tag=$tag;OutRoot=$session;
   Concurrency=8;Pairs=$plan.Pairs;Sprt=$plan.Sprt;FastChess=$FastChess;Book=$Book;Unattended=$true}
  $result=$null
  try{& (Join-Path $PSScriptRoot 'run_pack.ps1') @opts}
  finally{
   $log=Join-Path $out 'match.log'
   if(Test-Path -LiteralPath $log){
    $result=Read-HistoryResult (Get-Content -Raw -LiteralPath $log) $plan
    $record=@{Option=$Option;TC=$plan.TC;Sprt=$plan.Sprt;ExeSha256=$exeSha;NetSha256=$netSha;Threads=1;Hash=16;Concurrency=8;
     Book=$Book;BookSha256=(Get-FileHash -Algorithm SHA256 -LiteralPath $Book).Hash.ToLower();Pgn=(Join-Path $out 'games.pgn')}
    foreach($property in $result.PSObject.Properties){$record[$property.Name]=$property.Value}
    $record|ConvertTo-Json -Depth 5|Set-Content -LiteralPath (Join-Path $out 'RESULTS.json')
    @("Search SPRT: $Option ON vs OFF at $($plan.TC)","W/D/L: $($result.Wins)/$($result.Draws)/$($result.Losses), games $($result.Games)",
     "Score: $($result.Score)%",$result.Elo,$result.LLR,$result.Pentanomial,"Verdict: $($result.Verdict)",
     "SPRT: $($plan.Sprt)","Exe SHA-256: $exeSha","Net SHA-256: $netSha","PGN: $($record.Pgn)")|Set-Content -LiteralPath (Join-Path $out 'RESULTS.txt')
    Get-Content -LiteralPath (Join-Path $out 'RESULTS.txt')|ForEach-Object {Write-Host $_}
    foreach($history in (@((Join-Path $PSScriptRoot 'history'),(Join-Path $SharedPack 'history'))|Select-Object -Unique)){
     & (Join-Path $PSScriptRoot 'elo_history.ps1') -AddRow -Id ("search-"+$Option+'-'+$stamp+'-'+$tag) -HistoryDir $history -Kind 'search option SPRT' -What ($Option+' ON') -Baseline 'same exe, all new options OFF' -TC $plan.TC -Games "$($result.Games)" -Score "$($result.Score)%" -EloText $result.Elo -Verdict $result.Verdict -Status 'diagnostic' -Note ($result.LLR+'; '+$out) -Quiet
    }
   }
  }
  if(-not $result){throw 'Missing fastchess results'}
  if(-not $slow){
   if(-not(Test-SearchAdvance $result)){Write-Host '60+0.6 not started: fast run did not qualify';break}
   $fastIdentity=@{Net=$netSha;Exe=$exeSha}
  }
 }
}finally{Pop-Location;$lock.Dispose()}

