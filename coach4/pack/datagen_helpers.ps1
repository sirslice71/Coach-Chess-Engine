function Select-DatagenTeacher($Candidates) {
    $items=@($Candidates)
    if($items.Count -gt 1){throw ('Several Stockfish executables found; supply -Stockfish explicitly: '+(($items | ForEach-Object FullName) -join ', '))}
    if($items.Count -eq 1){return $items[0]}
    return $null
}
function Get-DatagenWeightArgs([bool]$Enabled,[bool]$NoWeight,[int]$Cp,[bool]$Resuming,[bool]$WeightExplicit,[bool]$CpExplicit) {
    if($Cp -lt 1){throw 'DisagreementCp must be positive'}
    if($NoWeight -and $Enabled -and $WeightExplicit){throw 'Choose -NoWeight or -WeightDisagreement, not both'}
    $result=@()
    if(-not $Resuming -or $WeightExplicit -or $NoWeight){
        if($Enabled -and -not $NoWeight){$result+='--weight-disagreement'}else{$result+='--no-weight'}
    }
    if(-not $Resuming -or $CpExplicit){$result+=@('--disagreement-cp',"$Cp")}
    return $result
}
function Find-LatestDatagenDataset([string]$Data,[switch]$CompleteOnly) {
    $root=Join-Path $Data 'selfplay'
    if(-not(Test-Path -LiteralPath $root)){throw "No dataset directory: $root"}
    $runs=@(Get-ChildItem -LiteralPath $root -Directory | Where-Object {
        (Test-Path -LiteralPath (Join-Path $_.FullName 'metadata.json')) -and
        (Test-Path -LiteralPath (Join-Path $_.FullName 'checkpoint.json')) -and
        (-not $CompleteOnly -or ((Test-Path -LiteralPath (Join-Path $_.FullName 'COMPLETE')) -and -not(Test-Path -LiteralPath (Join-Path $_.FullName 'INCOMPLETE'))))
    } | Sort-Object LastWriteTime -Descending)
    if(-not $runs.Count){throw 'No eligible checkpointed dataset found'}
    return $runs[0].FullName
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
