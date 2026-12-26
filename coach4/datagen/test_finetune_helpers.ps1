$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../pack/finetune_helpers.ps1')
$script:polls=0;$script:sleeps=0
function Get-FinetuneBusyProcesses {
    $script:polls++
    if($script:polls -le 2){[pscustomobject]@{ProcessName='coach4-datagen';Id=123}}
}
function Start-Sleep([int]$Seconds){$script:sleeps++}
Wait-FinetuneIdle 1
if($script:polls -ne 3 -or $script:sleeps -ne 2){throw 'Busy wait did not drain'}
$base=Join-Path ([IO.Path]::GetTempPath()) ('finetune-helper-'+[guid]::NewGuid())
New-Item -ItemType Directory $base | Out-Null
try {
    # Preflight fixtures only; do not invoke an approved launcher.
    $jan=Join-Path $base 'jan.binpack';$feb=Join-Path $base 'feb.binpack'
    Set-Content -LiteralPath $jan -Value 'synthetic Jan';Set-Content -LiteralPath $feb -Value 'synthetic Feb'
    $joined=Get-FinetuneLeelaData ($jan+'+'+$feb)
    if(($joined -split '\+').Count -ne 2){throw 'Two-month Leela pool lost a member'}
    foreach($bad in @($jan+'+'+(Join-Path $base 'missing.binpack'),$jan+'++'+$feb,'')){
        $refused=$false;try{Get-FinetuneLeelaData $bad|Out-Null}catch{$refused=$true}
        if(-not $refused){throw 'Missing/empty Leela member accepted'}
    }
    $cp=Join-Path $base 'checkpoint';$pub=Join-Path $base 'public pack';$nets=Join-Path $pub 'nets'
    New-Item -ItemType Directory -Force -Path $cp,$nets|Out-Null
    $q=Join-Path $cp 'quantised.bin';$best=Join-Path $nets 'current.bin';$pointer=Join-Path $pub 'BEST_NET.txt'
    Set-Content -LiteralPath $q -Value 'same synthetic net';Copy-Item -LiteralPath $q -Destination $best
    Set-Content -LiteralPath $pointer -Value 'nets/current.bin'
    Assert-FinetuneCheckpointBest $cp $pointer
    Set-Content -LiteralPath $best -Value 'promoted synthetic net'
    $refused=$false;try{Assert-FinetuneCheckpointBest $cp $pointer}catch{$refused=$true}
    if(-not $refused){throw 'Promoted best mismatch accepted'}
    Copy-Item -LiteralPath $q -Destination $best -Force
    Set-Content -LiteralPath $pointer -Value @('', $best)
    $refused=$false;try{Assert-FinetuneCheckpointBest $cp $pointer}catch{$refused=$true}
    if(-not $refused){throw 'Skipped an empty first line instead of refusing'}
    Set-Content -LiteralPath $pointer -Value '"nets/current.bin"'
    Assert-FinetuneCheckpointBest $cp $pointer
    Remove-Item -LiteralPath $q
    $refused=$false;try{Assert-FinetuneCheckpointBest $cp $pointer}catch{$refused=$true}
    if(-not $refused){throw 'Missing checkpoint quantised.bin accepted'}
    $ids=@('ft-q1536-2m-self0-v2','ft-q1536-2m-self3-v2')
    foreach($name in @('run_finetune_test.ps1','run_finetune_matches.ps1')){
        $tokens=$null;$errors=$null
        $ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot "../pack/$name"),[ref]$tokens,[ref]$errors)
        if($errors.Count){throw ($errors|Out-String)}
        $found=@($ast.FindAll({param($node) $node -is [Management.Automation.Language.StringConstantExpressionAst] -and $node.Value -like 'ft-q1536*'},$true)|ForEach-Object {$_.Value}|Sort-Object -Unique)
        if(($found -join ',') -ne ($ids -join ',')){throw "Wrong fine-tune ids in $name"}
        if($name -eq 'run_finetune_test.ps1'){
            $param=$ast.ParamBlock.Parameters|Where-Object {$_.Name.VariablePath.UserPath -eq 'Checkpoint'}
            if($param.DefaultValue.Value -ne 'G:\nnue-data\checkpoints-night\q1536-2m-sb160-160'){throw 'Wrong default checkpoint'}
            $param=$ast.ParamBlock.Parameters|Where-Object {$_.Name.VariablePath.UserPath -eq 'LeelaData'}
            if($param.DefaultValue.Value -ne 'G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack+G:\nnue-data\test80-2024-02-feb-2tb7p.min-v2.v6.binpack'){throw 'Wrong default Leela pool'}
            $checks=@($ast.FindAll({param($node) $node -is [Management.Automation.Language.CommandAst] -and $node.GetCommandName() -eq 'Assert-FinetuneCheckpointBest'},$true))
            if($checks.Count -ne 3){throw 'Recheck best at preflight, before build and immediately before each training run'}
        }
    }
    $folders=@()
    foreach($index in 1,2,3) {
        $folder=Join-Path $base "run-$index";New-Item -ItemType Directory $folder | Out-Null
        $folders+=$folder
        New-Item -ItemType File (Join-Path $folder 'positions-00.txt'),(Join-Path $folder 'COMPLETE') | Out-Null
        # Runs 1 and 2 are V2 pools; run 3 is an old V1 pool that must be refused.
        $mapName=if($index -eq 3){'leela-raw-cp-v1.tsv'}else{'leela-raw-cp-v2.tsv'}
        $lines=@(Get-Content -LiteralPath (Join-Path $PSScriptRoot "maps/$mapName") | Where-Object {$_ -and -not $_.StartsWith('#')})
        $knots=@($lines | ConvertFrom-Csv -Delimiter "`t" | ForEach-Object {
            @{input_cp=[double]::Parse($_.raw_cp,[Globalization.CultureInfo]::InvariantCulture);leela_cp=[double]::Parse($_.label,[Globalization.CultureInfo]::InvariantCulture)}
        })
        @{schema=3;score_units='raw-sf-calibrated-to-leela-cap-v1';dataset_id="fixture$index";relabelled_training_only=$true;uniform_weight=$true;
          row_filter=@{max_abs_raw=400;mates_excluded=$true};label_transform=@{mode='monotone';cap=2500;knots=$knots}} |
            ConvertTo-Json -Depth 10 | Set-Content (Join-Path $folder 'metadata.json')
        @{positions=20;weighted_rows=20}|ConvertTo-Json|Set-Content (Join-Path $folder 'stats.json')
    }
    # A COMPLETE folder with the right name must still prove its map.
    $night=Join-Path $base 'selfplay/run-test'
    $pool=Join-Path $base 'selfplay-relabel/run-test-leela-v2-raw400'
    New-Item -ItemType Directory -Force $night,$pool | Out-Null
    New-Item -ItemType File (Join-Path $night 'COMPLETE'),(Join-Path $pool 'COMPLETE') | Out-Null
    @{schema=3;score_units='wdl-logit-400-cap-1000-v1'} | ConvertTo-Json | Set-Content (Join-Path $night 'metadata.json')
    @{counts=@{games=1}} | ConvertTo-Json | Set-Content (Join-Path $night 'checkpoint.json')
    $relabel=Join-Path $PSScriptRoot '../pack/relabel_finetune_all.ps1'
    Copy-Item (Join-Path $folders[2] 'metadata.json') $pool
    $message='';$reported=@()
    try{& $relabel -Data $base 6>&1 | ForEach-Object {$reported+=[string]$_}}catch{$message=$_.Exception.Message}
    if($message -notmatch 'V1 map' -or $reported -match 'Already relabelled'){throw "Misnamed V1 pool accepted or misreported: $message"}
    Copy-Item (Join-Path $folders[0] 'metadata.json') $pool -Force
    $reported=& $relabel -Data $base 6>&1 | Out-String
    if($reported -notmatch 'Already relabelled with V2: run-test'){throw 'Correct V2 pool was not reused'}

    # Inspect the actual assignments without invoking an approved launcher.
    $mixPath=Join-Path $PSScriptRoot '../pack/run_mix_test.ps1'
    $mixAst=[Management.Automation.Language.Parser]::ParseFile($mixPath,[ref]$null,[ref]$null)
    $assignments=$mixAst.FindAll({param($node) $node -is [Management.Automation.Language.AssignmentStatementAst]},$true)
    $poolPath=@($assignments | Where-Object {$_.Left.Extent.Text -eq '$selfplay'})
    $ids=@($assignments | Where-Object {$_.Left.Extent.Text -eq '$id'})
    if($poolPath.Count -ne 1 -or $poolPath[0].Right.Expression.Value -ne 'G:\nnue-data\selfplay-relabel\run-20261220-003515-438-leela-v2-raw400\positions-00.txt'){
        throw 'Mix test must use the V2 raw400 pool'
    }
    if($ids.Count -ne 2 -or $ids[0].Right.Expression.Value -ne 'coach4-q1536-leela90-self10-v2' -or
       -not $ids[1].Right.Expression.Right.Value.Equals('-v2')){
        throw 'Default and custom-share mix ids must both end in -v2'
    }
    $v1Pool=Join-Path $folders[2] 'positions-00.txt'
    $folders=@($folders[0],$folders[1])
    $paths=@(Get-FinetuneSources '' $base)
    if($paths.Count -ne 2){throw 'Multiple-source discovery failed (the V1 pool must be skipped)'}
    $message='';try{Get-FinetuneSources $v1Pool $base|Out-Null}catch{$message=$_.Exception.Message}
    if($message -notmatch 'V1 map' -or $message -notmatch 'RELABEL_FINETUNE_ALL'){throw 'V1 pool not refused with a relabel message'}
    $explicit=@(Get-FinetuneSources ($paths -join '+') $base)
    if($explicit.Count -ne 2){throw 'Explicit + pool failed'}
    New-Item -ItemType File (Join-Path $folders[1] 'INCOMPLETE') | Out-Null
    if(@(Get-FinetuneSources '' $base).Count -ne 1){throw 'Incomplete source not skipped'}
    $refused=$false;try{Get-FinetuneSources ($paths -join '+') $base}catch{$refused=$true}
    if(-not $refused){throw 'Explicit bad source not refused'}
    Remove-Item -LiteralPath (Join-Path $folders[1] 'INCOMPLETE')
    foreach($spec in @(@('finetune_test',20,10),@('finetune_control',5,12))) {
        $folder=Join-Path $base $spec[0];New-Item -ItemType Directory $folder|Out-Null
        @('Coach pack: net (EvalFile=x) vs best (EvalFile=y) at 8+0.1','Games: 200, net score 52%',
          "Elo: $($spec[1]) +/- $($spec[2])",'PASS: SPRT accepted H1','Time losses and crashes: none') |
            Set-Content (Join-Path $folder 'SUMMARY.txt')
    }
    $a=Read-FinetuneResult (Join-Path $base 'finetune_test');$b=Read-FinetuneResult (Join-Path $base 'finetune_control')
    $d=Compare-FinetuneResults $a $b
    if($d.Delta -ne 15 -or [math]::Abs($d.Error-[math]::Sqrt(244)) -gt 1e-9){throw 'Comparison math failed'}
    $pack=Join-Path $base 'isolated-history/coach4/pack'
    New-Item -ItemType Directory -Force $pack | Out-Null
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot '../pack/elo_history.ps1') -Destination $pack
    foreach($name in @('finetune_test','finetune_control')){
        & (Join-Path $pack 'elo_history.ps1') -FromMatch (Join-Path $base $name) -Quiet -Note 'fine-tune test fixture'
    }
    $history=@(Import-Csv -LiteralPath (Join-Path $pack 'history/ELO-HISTORY.csv'))
    if($history.Count -ne 2 -or @($history|Where-Object {$_.Kind -ne 'fine-tune test'}).Count){throw 'History kind/row count incorrect'}
    foreach($probe in @(@('run_finetune_test.ps1',''),@('run_finetune_matches.ps1',''),@('run_mix_test.ps1',' -Match'),@('run_mix_test.ps1',' -Train'))) {
        # A fresh process without approval must fail immediately, before builds,
        # filesystem writes, busy waits or real data lookup.
        $name=$probe[0]
        $ps=if($PSVersionTable.PSEdition -eq 'Core'){(Get-Command pwsh).Source}else{(Get-Command powershell.exe).Source}
        $info=New-Object Diagnostics.ProcessStartInfo
        $info.FileName=$ps;$info.Arguments='-NoProfile -ExecutionPolicy Bypass -File "'+(Join-Path $PSScriptRoot "../pack/$name")+'"'+$probe[1]
        $info.UseShellExecute=$false;$info.CreateNoWindow=$true;$info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
        $proc=[Diagnostics.Process]::Start($info)
        $null=$proc.StandardOutput.ReadToEnd();$errorText=$proc.StandardError.ReadToEnd();$proc.WaitForExit()
        if($proc.ExitCode -eq 0 -or $errorText -notmatch 'HOLD'){throw "Approval gate missing: $name$($probe[1])"}
        $proc.Dispose()
    }
    Write-Host 'Fine-tune helpers PASS: busy wait, V2 relabel reuse, V2 mix pool and ids, two V2 sources, V1 refusal, mix-test HOLD, COMPLETE gate, explicit refusal, comparison, approval gates, two-month defaults, ids and checkpoint/best SHA refusal. No training or matches.'
} finally {
    $resolved=[IO.Path]::GetFullPath($base)
    if(-not $resolved.StartsWith([IO.Path]::GetFullPath([IO.Path]::GetTempPath()))){throw 'Unsafe test cleanup'}
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
