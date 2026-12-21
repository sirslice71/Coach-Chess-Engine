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
    @($Processes|Where-Object {
        if($_.ProcessId -eq $OwnPid){return $false}
        $name=[IO.Path]::GetFileNameWithoutExtension([string]$_.Name)
        ($name -match '^(fastchess|cargo|rustc|coach4-spsa|coach4-datagen|coach4-trainer|selfplay|self-play|gauntlet|tune)$') -or
        ($name -match '^(powershell|pwsh|python|python3|cmd)$' -and $_.CommandLine -match '(?i)(run[_-][^\s"]*(gauntlet|tune|selfplay|self.play|datagen)|overnight\.(ps1|cmd)|coach4-spsa)')
    })
}
function Get-HistoryBusy {Select-HistoryBusy @(Get-CimInstance Win32_Process -ErrorAction Stop) $PID}
function Wait-HistoryIdle {
    while($true){
        $busy=@(Get-HistoryBusy);if(-not $busy.Count){return}
        Write-Host ('Waiting for: '+(($busy|ForEach-Object {"$($_.Name) PID $($_.ProcessId): $($_.CommandLine)"}) -join '; '))
        Start-Sleep -Seconds 30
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
