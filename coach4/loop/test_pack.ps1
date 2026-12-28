# Offline contract tests. The fixture has no real match or build commands.
$ErrorActionPreference='Stop'
$source=Join-Path $PSScriptRoot '../pack'
foreach ($name in 'run_datagen','check_datagen_run','relabel_finetune_all','night_train','night_finetune','run_pack','run_net_vs_net','elo_history') {
    $errors=$null
    [Management.Automation.Language.Parser]::ParseFile((Join-Path $source "$name.ps1"),[ref]$null,[ref]$errors) | Out-Null
    if ($errors) { throw ($errors | Out-String) }
}
$root=Join-Path $env:RUNNER_TEMP ("pack contract "+[guid]::NewGuid())
$pack=Join-Path $root 'loop/coach4/pack'
$shared=Join-Path $root 'live/coach4/pack'
New-Item -ItemType Directory -Force $pack,$shared | Out-Null
Copy-Item (Join-Path $source 'elo_history.ps1') $pack
Copy-Item (Join-Path $source 'uci_probe.*') $pack
$runner=Join-Path $pack 'run_net_vs_net.ps1'
(Get-Content (Join-Path $source 'run_net_vs_net.ps1') -Raw).Replace('coach4-nnue.exe','fixture.cmd') | Set-Content $runner
"@echo EvalFile fixture loaded" | Set-Content (Join-Path $pack 'fixture.cmd') -Encoding ascii
'throw "Unexpected match launch"' | Set-Content (Join-Path $pack 'run_pack.ps1')
$old=Join-Path $root 'old.bin'
$new=Join-Path $root 'new.bin'
'old' | Set-Content $old
'new' | Set-Content $new
$oldSha=(Get-FileHash $old).Hash.ToLowerInvariant()
$newSha=(Get-FileHash $new).Hash.ToLowerInvariant()
$pointer=Join-Path $shared 'BEST_NET.txt'
function Test-Decision([string]$decision,[int]$games,[bool]$keep,[bool]$measure=$false,[bool]$invalid=$false) {
    $tag='net_fixture_vs_'+[guid]::NewGuid().ToString('N')
    $dir=Join-Path $pack "matches/$($tag)_8p01"
    New-Item -ItemType Directory -Force $dir | Out-Null
    $a=Join-Path $shared ("nets\net-"+$newSha.Substring(0,12)+'.bin')
    $b=Join-Path $shared ("nets\net-"+$oldSha.Substring(0,12)+'.bin')
    $header="Coach pack: new-$($newSha.Substring(0,8)) (EvalFile=$a) vs best-$($oldSha.Substring(0,8)) (EvalFile=$b) at 8+0.1"
    @($header,"Games: $games, new score 51%",'Elo: 30 +/- 5',$decision,'Time losses and crashes: none') | Set-Content (Join-Path $dir 'SUMMARY.txt')
    @($old,"SHA-256: $oldSha") | Set-Content $pointer
    $options=@{LoopTag=$tag;SharedPack=$shared;New=$new;Old=$old;AutoPromote=(-not $measure);Measure=$measure;SkipBuild=$true}
    if (-not $measure -and -not $invalid) {
        $options.AutoPromote=$false
        & $runner @options -ScreenOnly
        if ((Get-Content $pointer -TotalCount 1) -ne $old) { throw 'First match promoted' }
        if ($keep) {
            $file=Join-Path $dir 'decision.json'
            @{stage='match';decision='promote';candidateSha=$newSha;bestSha=$oldSha;lastResults=@{
                match=@{folder=$dir;summarySha=(Get-FileHash (Join-Path $dir 'SUMMARY.txt')).Hash;llr=1;srand=1}
                confirm=@{srand=2};combined=@{games=8000;llr=1;elo=4;error=5}
            }} | ConvertTo-Json -Depth 5 | Set-Content $file -Encoding utf8
            $options.AutoPromote=$true
            $options.DecisionFile=$file
        } else { $options.ScreenOnly=$true }
    }
    if ($invalid) { $options.AutoPromote=$false; $options.ScreenOnly=$true }
    $failed=$false
    try { & $runner @options } catch { if (-not $invalid) { throw }; $failed=$true }
    if ($failed -ne $invalid) { throw "Unexpected acceptance: $decision" }
    if ($keep) { & $runner @options }
    $current=Get-Content $pointer -TotalCount 1
    if (((Get-FileHash $current).Hash -eq $newSha) -ne $keep) { throw "Wrong promotion: $decision" }
    if (-not $invalid) {
        foreach ($attempt in 1,2) {
            & (Join-Path $pack 'elo_history.ps1') -HistoryDir (Join-Path $shared 'history') -FromMatch $dir -Note 'Self-play share 0.009999' -Quiet
        }
        $rows=@(Import-Csv (Join-Path $shared 'history/ELO-HISTORY.csv') | Where-Object Id -eq "$($tag)_8p01")
        if ([regex]::Matches($rows[0].Note,'Self-play share 0\.009999').Count -ne 1) { throw 'Lost or duplicate share' }
        if ($rows.Count -ne 1 -or (($rows[0].Status -like 'kept*') -ne $keep)) { throw "Wrong history: $decision" }
    }
}
Test-Decision 'PASS: SPRT accepted H1' 900 $true
Test-Decision 'REJECT: SPRT accepted H0' 800 $false
Test-Decision 'UNDECIDED: at cap (LLR 1.00 of 2.94)' 4000 $true
Test-Decision 'UNDECIDED: at cap (LLR 0.99 of 2.94)' 4000 $false
Test-Decision 'UNDECIDED: short (LLR 1.50 of 2.94)' 3998 $false $false $true
Test-Decision 'PASS: measured' 4000 $false $true

# Power lost after fastchess finished, before SUMMARY.txt. The sentinel
# executable must never be invoked while recovering the fixed match.
Copy-Item (Join-Path $source 'run_pack.ps1') $pack -Force
$tag='net_loop-000004-ft3_vs_confirm'
$dir=Join-Path $pack "matches/$($tag)_8p01"
New-Item -ItemType Directory -Force $dir | Out-Null
$sentinel=Join-Path $pack 'never.cmd'
"@echo launched > launched.txt" | Set-Content $sentinel -Encoding ascii
$hash=(Get-FileHash $sentinel).Hash.ToLowerInvariant()
@("candidate: new, exe sha256 $hash, options ", "candidate files: ",
  "baseline: best, exe sha256 $hash, options ", "baseline files: ",
  "tc: 8+0.1", "pairs: 2000", "sprt: ", "baseline not coach: False", "srand: 10") |
    Set-Content (Join-Path $dir 'settings.txt')
'{}' | Set-Content (Join-Path $dir 'config.json')
@('Elo: -2.17 +/- 7.70','Games: 4000, Wins: 1071, Losses: 1096, Draws: 1833, Points: 1987.5 (49.69 %)',
  'Finished match') | Set-Content (Join-Path $dir 'match.log')
$options=@{TC='8+0.1';CandidateExe=$sentinel;BaselineExe=$sentinel;CandidateName='new';BaselineName='best'
           CandidateOption='';BaselineOption='';Pairs=2000;Srand=10;Tag=$tag;FastChess=$sentinel;Unattended=$true}
& (Join-Path $pack 'run_pack.ps1') @options
if ((Test-Path (Join-Path $dir 'launched.txt')) -or
    (Get-Content (Join-Path $dir 'SUMMARY.txt'))[3] -notlike 'NEAR MISS:*') { throw 'Fixed match replayed or lost' }
