# Preflight only: no processes, writes, training or matches.
function Get-FinetuneLeelaData([string]$LeelaData) {
    $parts=@($LeelaData -split '\+' | ForEach-Object {$_.Trim()})
    if(-not $parts.Count -or @($parts|Where-Object {-not $_}).Count){throw '-LeelaData needs nonempty + joined binpack paths'}
    $resolved=@()
    foreach($part in $parts){
        if(-not(Test-Path -LiteralPath $part -PathType Leaf)){throw "Leela binpack missing: $part"}
        $resolved+=(Resolve-Path -LiteralPath $part).Path
    }
    return ($resolved -join '+')
}
function Assert-FinetuneCheckpointBest([string]$Checkpoint,[string]$BestNetFile) {
    $quantised=Join-Path $Checkpoint 'quantised.bin'
    if(-not(Test-Path -LiteralPath $quantised -PathType Leaf)){throw "Checkpoint quantised.bin missing: $quantised"}
    if(-not(Test-Path -LiteralPath $BestNetFile -PathType Leaf)){throw "BEST_NET.txt missing: $BestNetFile"}
    $first=Get-Content -LiteralPath $BestNetFile -TotalCount 1|Select-Object -First 1
    if([string]::IsNullOrWhiteSpace($first)){throw "BEST_NET.txt first line is empty: $BestNetFile"}
    $best=$first.Trim().Trim('"')
    if(-not[IO.Path]::IsPathRooted($best)){$best=Join-Path (Split-Path -Parent $BestNetFile) $best}
    if(-not(Test-Path -LiteralPath $best -PathType Leaf)){throw "BEST_NET target missing: $best"}
    $checkpointSha=(Get-FileHash -Algorithm SHA256 -LiteralPath $quantised).Hash.ToLower()
    $bestSha=(Get-FileHash -Algorithm SHA256 -LiteralPath $best).Hash.ToLower()
    Write-Host "Checkpoint quantised.bin SHA-256: $checkpointSha ($quantised)"
    Write-Host "Current BEST_NET SHA-256: $bestSha ($best)"
    if($checkpointSha -ne $bestSha){throw 'Checkpoint quantised.bin is not the current BEST_NET; refusing fine tuning'}
}

function Test-FinetuneMapKnots($Transform,[string]$MapName) {
    if($Transform.mode -ne 'monotone'){return $false}
    $lines=@(Get-Content -LiteralPath (Join-Path $PSScriptRoot "../datagen/maps/$MapName") | Where-Object {$_ -and -not $_.StartsWith('#')})
    $expected=@($lines | ConvertFrom-Csv -Delimiter "`t")
    if(@($Transform.knots).Count -ne $expected.Count){return $false}
    $inv=[Globalization.CultureInfo]::InvariantCulture
    for($i=0;$i -lt $expected.Count;$i++) {
        if([math]::Abs($Transform.knots[$i].input_cp-[double]::Parse($expected[$i].raw_cp,$inv)) -gt 1e-9 -or
           [math]::Abs($Transform.knots[$i].leela_cp-[double]::Parse($expected[$i].label,$inv)) -gt 1e-9){return $false}
    }
    return $true
}
# Sir chose the V2 win-chance map for the fine-tune (Dec 22). V1 is kept only
# to recognise old pools and refuse them with a clear message.
function Test-FinetuneV2Map($Transform) {Test-FinetuneMapKnots $Transform 'leela-raw-cp-v2.tsv'}
function Test-FinetuneV1Map($Transform) {Test-FinetuneMapKnots $Transform 'leela-raw-cp-v1.tsv'}
# Shared preflight/math only: dot-sourcing never builds or starts a process.
function Get-FinetuneBusyProcesses {
    @(Get-Process -ErrorAction SilentlyContinue | Where-Object {
        $_.ProcessName -match '^(fastchess|(?:coach4-)?trainer|(?:coach4-)?datagen)(\.exe)?$'
    })
}
function Wait-FinetuneIdle([int]$PollSeconds=30) {
    while($true) {
        $busy=@(Get-FinetuneBusyProcesses)
        if(-not $busy.Count){return}
        Write-Host ('Waiting for idle PC: '+(($busy | ForEach-Object {"$($_.ProcessName) PID $($_.Id)"}) -join ', '))
        Start-Sleep -Seconds $PollSeconds
    }
}
function Get-Lc0PoolSha([string]$File) {
    $stream = [IO.File]::OpenRead($File)
    $hash = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($hash.ComputeHash($stream)).Replace('-','') }
    finally { $stream.Dispose(); $hash.Dispose() }
}
function Get-FinetuneSources([string]$Given,[string]$Root,[switch]$Lc0) {
    $explicit=[bool]$Given
    if($explicit) {$files=@($Given -split '\+' | ForEach-Object {$_.Trim()} | Where-Object {$_})}
    else {
        $files=@(Get-ChildItem -LiteralPath $Root -Directory -ErrorAction SilentlyContinue | Sort-Object Name |
            ForEach-Object {Join-Path $_.FullName 'positions-00.txt'} | Where-Object {Test-Path -LiteralPath $_})
    }
    $selected=@();$seen=@{}
    foreach($file in $files) {
        $dir=Split-Path -Parent $file
        try {
            $meta=Get-Content -Raw -LiteralPath (Join-Path $dir 'metadata.json') | ConvertFrom-Json
            $counts=(Get-Content -Raw -LiteralPath (Join-Path $dir 'stats.json') | ConvertFrom-Json)
            $common=(Test-Path -LiteralPath (Join-Path $dir 'COMPLETE')) -and -not (Test-Path -LiteralPath (Join-Path $dir 'INCOMPLETE')) -and
                $meta.schema -eq 3 -and $meta.label_transform.cap -eq 2500 -and $meta.relabelled_training_only -eq $true -and $meta.uniform_weight -eq $true -and
                $meta.row_filter.max_abs_raw -eq 400 -and $meta.row_filter.mates_excluded -eq $true -and
                $counts.positions -gt 0 -and $counts.positions -eq $counts.weighted_rows
            if($Lc0){
                if(-not ($common -and $meta.score_units -eq 'lc0-q-leela-cap-v1' -and
                    $meta.label_transform.mode -eq 'lc0-q' -and $meta.lc0.nodes -eq 100 -and $meta.lc0.version -eq 1 -and
                    $meta.lc0.positions -eq $counts.positions -and
                    $meta.lc0.lc0Sha256 -eq 'e32164ceb85ab128e6fe5e02d34cf17608d638335ae7d519f82a58c372e9666b' -and
                    $meta.lc0.netSha256 -eq 'baa560022c7bd3407d56915bfdf2c9c671175688a6e16b1a14471dbe6b3cdbfd' -and
                    $meta.outputSha256.'positions-00.txt' -eq (Get-Lc0PoolSha $file))){
                    throw "Invalid lc0 training source: $file"
                }
            }else{
                $common=$common -and $meta.score_units -eq 'raw-sf-calibrated-to-leela-cap-v1'
                if($common -and (Test-FinetuneV1Map $meta.label_transform)){throw "Relabelled with the V1 map; the fine-tune takes V2 only. Run RELABEL_FINETUNE_ALL.cmd to make a V2 pool: $file"}
                if(-not ($common -and (Test-FinetuneV2Map $meta.label_transform))){throw "Not a COMPLETE uniform V2 raw400 pool: $file"}
            }
            $key=[string]$meta.dataset_id
            if(-not $key){throw "Dataset id missing: $file"}
            if($seen.ContainsKey($key)){throw "Duplicate underlying dataset $key in fine-tune pool"}
            $seen[$key]=$true
            $selected+=(Resolve-Path -LiteralPath $file).Path
            Write-Host "Fine-tune source: $file ($($counts.positions) rows)"
        } catch {
            if($explicit -or $Lc0 -or $_.Exception.Message -like 'Duplicate underlying*'){throw}
            Write-Host "Skipped: $($_.Exception.Message)"
        }
    }
    if($Lc0 -and -not $selected.Count){throw "No completed lc0 pools under $Root"}
    if(-not $selected.Count){throw 'No eligible V2 selfplay pools. Run RELABEL_FINETUNE_ALL.cmd after the self-play nights first.'}
    return $selected
}
function Read-FinetuneResult([string]$Folder) {
    $lines=@(Get-Content -LiteralPath (Join-Path $Folder 'SUMMARY.txt'))
    if($lines.Count -lt 4 -or $lines[3] -like 'Not finished*'){throw "Unfinished pack: $Folder"}
    if($lines[1] -notmatch 'Games: (\d+), .* score ([\d.]+)%'){throw "Missing score: $Folder"}
    $n=[int]$Matches[1];$score=$Matches[2]
    if($lines[2] -notmatch 'Elo:\s*(-?[\d.]+)\s*\+/-\s*([\d.]+)'){throw "Missing Elo/error: $Folder"}
    $inv=[Globalization.CultureInfo]::InvariantCulture
    [pscustomobject]@{Net=(Split-Path -Leaf $Folder);Games=$n;Score=$score;Elo=[double]::Parse($Matches[1],$inv);
        Error=[double]::Parse($Matches[2],$inv);Verdict=$lines[3];Problems=($lines | Select-Object -Skip 4) -join '; '}
}
function Compare-FinetuneResults($Test,$Control) {
    [pscustomobject]@{Delta=($Test.Elo-$Control.Elo);Error=[math]::Sqrt($Test.Error*$Test.Error+$Control.Error*$Control.Error);
        Method='Approximate independent 95% errors in quadrature; shared openings/covariance and SPRT optional stopping are not modelled. Not a direct head-to-head estimate.'}
}
