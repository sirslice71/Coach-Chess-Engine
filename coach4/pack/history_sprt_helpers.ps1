# Importing this helper never builds or starts games.
function Get-HistoryPlan([string]$Option,[bool]$Slow,[bool]$HasThreads=$false) {
    if($Option -notin @('CaptureHistory','ContinuationHistory','Both')){throw 'Choose CaptureHistory, ContinuationHistory or Both'}
    $cap=$Option -in @('CaptureHistory','Both');$cont=$Option -in @('ContinuationHistory','Both')
    $thread=if($HasThreads){';Threads=1'}else{''}
    [pscustomobject]@{Option=$Option;TC=$(if($Slow){'60+0.6'}else{'8+0.1'});Pairs=$(if($Slow){2000}else{15000});
        Cap=$(if($Slow){4000}else{30000});Concurrency=8;Hash=16;Threads=1
        Sprt=$(if($Slow){'elo0=-3 elo1=1 alpha=0.05 beta=0.05 model=normalized'}else{'elo0=0 elo1=3 alpha=0.05 beta=0.05 model=normalized'})
        Candidate=("CaptureHistory="+$cap.ToString().ToLower()+";ContinuationHistory="+$cont.ToString().ToLower()+$thread)
        Baseline=('CaptureHistory=false;ContinuationHistory=false'+$thread)}
}
function Select-HistoryBusy($Processes,[int]$OwnPid) {
    $commands='(?i)(run_(clocklead_gauntlet|pack|nnue_pack|net_vs_net|calibration|tune_check|search_tune|loss_mining|datagen|finetune_(test|matches))\.ps1|overnight\.ps1|verify\.py|make_release\.py|build_pgo\.py|training_totals\.py|RELABEL_FINETUNE_LATEST|run_tune\.py)'
    @($Processes|Where-Object {
        if($_.ProcessId -eq $OwnPid){return $false}
        $name=[IO.Path]::GetFileNameWithoutExtension([string]$_.Name)
        ($name -match '^(fastchess|cargo|rustc|coach4-trainer|coach4-datagen|coach4-spsa|loss_miner|selfplay|self-play|gauntlet|tune)$') -or
        ([string]$_.CommandLine -match $commands)
    })
}
function Get-HistoryBusy {Select-HistoryBusy @(Get-CimInstance Win32_Process -ErrorAction Stop) $PID}
function Get-HistorySeconds {[Diagnostics.Stopwatch]::GetTimestamp()/[double][Diagnostics.Stopwatch]::Frequency}
function Wait-HistoryIdle {
    $idleSince=$null;$lastReport=$null
    while($true){
        $busy=@(Get-HistoryBusy);$now=Get-HistorySeconds
        if($busy.Count){$idleSince=$null}
        elseif($null -eq $idleSince){$idleSince=$now}
        if($null -ne $idleSince -and ($now-$idleSince) -ge 180){return}
        if($null -eq $lastReport -or ($now-$lastReport) -ge 60){
            if($busy.Count){
                Write-Host ('Waiting for: '+(($busy|ForEach-Object {"$($_.Name) PID $($_.ProcessId): $($_.CommandLine)"}) -join '; '))
            }else{
                Write-Host ('Waiting for 3 straight idle minutes: {0:N0}/180 seconds idle.' -f ($now-$idleSince))
            }
            $lastReport=$now
        }
        Start-Sleep -Seconds 5
    }
}
function Read-HistoryBestNet([string]$BestNetFile) {
    $pointer=(Resolve-Path -LiteralPath $BestNetFile).Path
    $line=Get-Content -LiteralPath $pointer|ForEach-Object {$_.Trim()}|Where-Object {$_ -and -not $_.StartsWith('#')}|Select-Object -First 1
    if(-not $line){throw "BEST_NET.txt has no net path: $pointer"}
    $net=$line.Trim('"')
    if(-not [IO.Path]::IsPathRooted($net)){$net=Join-Path (Split-Path $pointer) $net}
    $net=(Resolve-Path -LiteralPath $net).Path
    [pscustomobject]@{Path=$net;Sha256=(Get-FileHash -Algorithm SHA256 -LiteralPath $net).Hash.ToLower()}
}
function Get-HistoryReadyEngine([string]$BestNetFile,[scriptblock]$Prepare) {
    while($true){
        Wait-HistoryIdle
        $selected=Read-HistoryBestNet $BestNetFile
        $engine=& $Prepare $selected
        # Compilation is busy work: require a new idle window before playing.
        Wait-HistoryIdle
        $latest=Read-HistoryBestNet $BestNetFile
        if($latest.Sha256 -ne $selected.Sha256){
            Write-Host "BEST_NET changed while waiting: $($selected.Sha256) -> $($latest.Sha256); preparing the latest net."
            continue
        }
        return [pscustomobject]@{Net=$latest;Engine=$engine}
    }
}
function Resolve-HistoryFile([string]$Given,[string[]]$Candidates,[string]$Name,[string]$SharedPack) {
    if($Given){if(-not(Test-Path -LiteralPath $Given -PathType Leaf)){throw "Missing $Name file: $Given"};return (Resolve-Path -LiteralPath $Given).Path}
    foreach($path in $Candidates){if(Test-Path -LiteralPath $path -PathType Leaf){return (Resolve-Path -LiteralPath $path).Path}}
    $cmd=Get-Command $Name -CommandType Application -ErrorAction SilentlyContinue|Select-Object -First 1
    if($cmd){return $cmd.Source}
    $hits=@()
    foreach($root in @($SharedPack,(Join-Path $env:USERPROFILE 'Downloads'),'G:\nnue-data')){
        if(Test-Path -LiteralPath $root){$hits+=Get-ChildItem -LiteralPath $root -Filter $Name -File -Recurse -Depth 5 -ErrorAction SilentlyContinue}
    }
    $hits=@($hits|Sort-Object FullName -Unique)
    if($hits.Count -ne 1){throw "Cannot identify unique $Name ($($hits.Count) candidates); supply an explicit path"}
    $hits[0].FullName
}
function Read-HistoryResult([string]$Text,$Plan) {
    $stats=[regex]::Matches($Text,'Games:\s*(\d+),\s*Wins:\s*(\d+),\s*Losses:\s*(\d+),\s*Draws:\s*(\d+),\s*Points:\s*([\d.]+)\s*\(([\d.]+)\s*%\)')
    if(-not $stats.Count){throw 'No complete fastchess W/L/D statistics'}
    $g=$stats[$stats.Count-1].Groups;$n=[int]$g[1].Value;$w=[int]$g[2].Value;$l=[int]$g[3].Value;$d=[int]$g[4].Value
    if($w+$l+$d -ne $n -or $n -gt $Plan.Cap){throw 'Invalid game count or cap exceeded'}
    $elo=[regex]::Matches($Text,'(?m)^\s*Elo:.*$');$llr=[regex]::Matches($Text,'(?m)^\s*LLR:.*$')
    if(-not $elo.Count -or -not $llr.Count){throw 'Missing Elo or LLR'}
    $said=[regex]::Matches($Text,'(H[01]) was accepted')
    $verdict=if($said.Count){if($said[$said.Count-1].Groups[1].Value -eq 'H1'){'PASS'}else{'REJECT'}}
        elseif($n -ge $Plan.Cap){'INCONCLUSIVE'}else{'STOPPED'}
    $penta=[regex]::Matches($Text,'(?m)^\s*Ptnml.*$')
    [pscustomobject]@{Games=$n;Wins=$w;Draws=$d;Losses=$l;Score=$g[6].Value;Points=$g[5].Value;
        Elo=$elo[$elo.Count-1].Value.Trim();LLR=$llr[$llr.Count-1].Value.Trim();Verdict=$verdict;
        Pentanomial=$(if($penta.Count){$penta[$penta.Count-1].Value.Trim()}else{'not printed'})}
}
function Find-HistoryPass([string]$Root,[string]$Option,[string]$ExeSha,[string]$NetSha) {
    $found=@()
    foreach($dir in @(Get-ChildItem -LiteralPath $Root -Directory -ErrorAction SilentlyContinue)){
        $file=Join-Path $dir.FullName 'RESULTS.json';if(-not(Test-Path -LiteralPath $file)){continue}
        try{$r=Get-Content -Raw -LiteralPath $file|ConvertFrom-Json}catch{continue}
        if($r.Option -eq $Option -and $r.TC -eq '8+0.1' -and $r.Verdict -eq 'PASS' -and $r.ExeSha256 -eq $ExeSha -and
           $r.NetSha256 -eq $NetSha -and $r.Sprt -eq 'elo0=0 elo1=3 alpha=0.05 beta=0.05 model=normalized'){$found+=$file}
    }
    if(-not $found.Count){throw "60s requires an 8+0.1 H1 PASS for $Option with this exact executable and net"}
    ($found|Sort-Object|Select-Object -Last 1)
}
