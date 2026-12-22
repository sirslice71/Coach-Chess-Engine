function Select-DatagenTeacher($Candidates) {
    $items=@($Candidates)
    if($items.Count -gt 1){throw ('Several Stockfish executables found; supply -Stockfish explicitly: '+(($items | ForEach-Object FullName) -join ', '))}
    if($items.Count -eq 1){return $items[0]}
    return $null
}
function Get-DatagenWeightArgs([bool]$Enabled,[bool]$NoWeight,[int]$Wdl,[bool]$Resuming,[bool]$WeightExplicit,[bool]$WdlExplicit) {
    if($Wdl -lt 0 -or $Wdl -gt 100){throw 'DisagreementWdl must be from 0 to 100'}
    if($NoWeight -and $Enabled -and $WeightExplicit){throw 'Choose -NoWeight or -WeightDisagreement, not both'}
    $result=@()
    if(-not $Resuming -or $WeightExplicit -or $NoWeight){
        if($Enabled -and -not $NoWeight){$result+='--weight-disagreement'}else{$result+='--no-weight'}
    }
    if(-not $Resuming -or $WdlExplicit){$result+=@('--disagreement-wdl',"$Wdl")}
    return $result
}
function Find-LatestDatagenDataset([string]$Data,[switch]$CompleteOnly) {
    $root=Join-Path $Data 'selfplay'
    if(-not(Test-Path -LiteralPath $root)){throw "No dataset directory: $root"}
    $runs=@(foreach($dir in (Get-ChildItem -LiteralPath $root -Directory)){
        if(-not(Test-Path -LiteralPath (Join-Path $dir.FullName 'metadata.json'))){continue}
        try{$metadata=Get-Content -LiteralPath (Join-Path $dir.FullName 'metadata.json') -Raw | ConvertFrom-Json}catch{continue}
        if(-not $CompleteOnly -and $metadata.relabelled_training_only){continue}
        if($metadata.schema -ne 3 -or $metadata.score_units -ne 'wdl-logit-400-cap-1000-v1'){continue}
        $checkpoint=Join-Path $dir.FullName 'checkpoint.json'
        if(-not(Test-Path -LiteralPath $checkpoint)){continue}
        if($CompleteOnly -and (-not(Test-Path -LiteralPath (Join-Path $dir.FullName 'COMPLETE')) -or (Test-Path -LiteralPath (Join-Path $dir.FullName 'INCOMPLETE')))){continue}
        try{$counts=(Get-Content -LiteralPath $checkpoint -Raw | ConvertFrom-Json).counts}catch{continue}
        $games=0L;$positions=0L
        if(-not [long]::TryParse([string]$counts.games,[ref]$games) -or -not [long]::TryParse([string]$counts.positions,[ref]$positions)){continue}
        if($games -le 0 -or $positions -lt 0){continue}
        [pscustomobject]@{Path=$dir.FullName;Games=$games;Positions=$positions;Time=$dir.LastWriteTime}
    })
    $runs=@($runs | Sort-Object Time -Descending)
    if(-not $runs.Count){throw 'No eligible schema 3 checkpointed dataset with at least one finished game found'}
    $selected=$runs[0]
    Write-Host ("Selected dataset: {0}; games={1} positions={2}" -f $selected.Path,$selected.Games,$selected.Positions)
    return $selected.Path
}
# Every finished self-play night (schema 3, COMPLETE, no INCOMPLETE, at least
# one game), oldest first by folder name. Used to relabel all nights at once.
function Get-CompleteDatagenDatasets([string]$Data) {
    $root=Join-Path $Data 'selfplay'
    if(-not(Test-Path -LiteralPath $root)){throw "No dataset directory: $root"}
    @(foreach($dir in (Get-ChildItem -LiteralPath $root -Directory | Sort-Object Name)){
        if(-not(Test-Path -LiteralPath (Join-Path $dir.FullName 'metadata.json'))){continue}
        try{$metadata=Get-Content -LiteralPath (Join-Path $dir.FullName 'metadata.json') -Raw | ConvertFrom-Json}catch{continue}
        if($metadata.relabelled_training_only){continue}
        if($metadata.schema -ne 3 -or $metadata.score_units -ne 'wdl-logit-400-cap-1000-v1'){continue}
        if(-not(Test-Path -LiteralPath (Join-Path $dir.FullName 'COMPLETE')) -or (Test-Path -LiteralPath (Join-Path $dir.FullName 'INCOMPLETE'))){continue}
        $checkpoint=Join-Path $dir.FullName 'checkpoint.json'
        if(-not(Test-Path -LiteralPath $checkpoint)){continue}
        try{$counts=(Get-Content -LiteralPath $checkpoint -Raw | ConvertFrom-Json).counts}catch{continue}
        $games=0L
        if(-not [long]::TryParse([string]$counts.games,[ref]$games) -or $games -le 0){continue}
        $dir.FullName
    })
}
function Get-DatagenFingerprint([string]$Run) {
    $parts=@(foreach($name in @('metadata.json','checkpoint.json','stats.json')){
        $path=Join-Path $Run $name
        if(Test-Path -LiteralPath $path){(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash}else{'missing'}
    })
    return ($parts -join ':')
}
function Get-DatagenFailureMessage([string]$Out,[bool]$Resuming,[string]$Before,[string]$After,[bool]$Complete,[bool]$Incomplete) {
    if($Resuming -and $Before -and $Before -eq $After -and $Complete -and -not $Incomplete){
        return "Resume was refused; dataset is unchanged and remains COMPLETE at $Out"
    }
    if($Incomplete){return "Datagen failed; INCOMPLETE output retained at $Out"}
    if($Complete){return "Datagen failed after the dataset reached COMPLETE; inspect RUN-SUMMARY.txt at $Out"}
    return "Datagen failed before durable completion; inspect the error and output at $Out"
}
function Find-DatagenBook([string]$Given,[string]$Data,[string]$Repo,[string]$BestNet) {
    if($Given){return (Resolve-Path -LiteralPath $Given).Path}
    foreach($root in @($Data,(Join-Path $env:USERPROFILE 'Downloads'),(Join-Path $Repo 'coach4/pack'),(Split-Path -Parent $BestNet),(Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $BestNet))))){
        if($root -and (Test-Path -LiteralPath $root)){
            $hit=Get-ChildItem -LiteralPath $root -Filter '8moves_v3.pgn' -File -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
            if($hit){return $hit.FullName}
        }
    }
    throw '8moves_v3.pgn not found. Supply -Book with its full path.'
}
function Copy-DatagenBook([string]$Book,[string]$Data,[string]$Repo,[string]$BestNet) {
    New-Item -ItemType Directory -Force -Path $Data | Out-Null
    $target=Join-Path $Data '8moves_v3.pgn'
    if(Test-Path -LiteralPath $target){return $target}
    $source=Find-DatagenBook $Book $Data $Repo $BestNet
    Copy-Item -LiteralPath $source -Destination $target
    return $target
}
