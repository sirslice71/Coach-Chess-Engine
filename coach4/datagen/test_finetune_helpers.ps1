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
    $folders=@()
    foreach($index in 1,2) {
        $folder=Join-Path $base "run-$index";New-Item -ItemType Directory $folder | Out-Null
        $folders+=$folder
        New-Item -ItemType File (Join-Path $folder 'positions-00.txt'),(Join-Path $folder 'COMPLETE') | Out-Null
        $lines=@(Get-Content -LiteralPath (Join-Path $PSScriptRoot 'maps/leela-raw-cp-v1.tsv') | Where-Object {$_ -and -not $_.StartsWith('#')})
        $knots=@($lines | ConvertFrom-Csv -Delimiter "`t" | ForEach-Object {
            @{input_cp=[double]::Parse($_.raw_cp,[Globalization.CultureInfo]::InvariantCulture);leela_cp=[double]::Parse($_.label,[Globalization.CultureInfo]::InvariantCulture)}
        })
        @{schema=3;score_units='raw-sf-calibrated-to-leela-cap-v1';dataset_id="fixture$index";relabelled_training_only=$true;uniform_weight=$true;
          row_filter=@{max_abs_raw=400;mates_excluded=$true};label_transform=@{mode='monotone';cap=2500;knots=$knots}} |
            ConvertTo-Json -Depth 10 | Set-Content (Join-Path $folder 'metadata.json')
        @{positions=20;weighted_rows=20}|ConvertTo-Json|Set-Content (Join-Path $folder 'stats.json')
    }
    $paths=@(Get-FinetuneSources '' $base)
    if($paths.Count -ne 2){throw 'Multiple-source discovery failed'}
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
    foreach($name in @('run_finetune_test.ps1','run_finetune_matches.ps1')) {
        # A fresh process without approval must fail immediately, before builds,
        # filesystem writes, busy waits or real data lookup.
        $ps=if($PSVersionTable.PSEdition -eq 'Core'){(Get-Command pwsh).Source}else{(Get-Command powershell.exe).Source}
        $info=New-Object Diagnostics.ProcessStartInfo
        $info.FileName=$ps;$info.Arguments='-NoProfile -ExecutionPolicy Bypass -File "'+(Join-Path $PSScriptRoot "../pack/$name")+'"'
        $info.UseShellExecute=$false;$info.CreateNoWindow=$true;$info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
        $proc=[Diagnostics.Process]::Start($info)
        $null=$proc.StandardOutput.ReadToEnd();$errorText=$proc.StandardError.ReadToEnd();$proc.WaitForExit()
        if($proc.ExitCode -eq 0 -or $errorText -notmatch 'HOLD'){throw "Approval gate missing: $name"}
        $proc.Dispose()
    }
    Write-Host 'Fine-tune helpers PASS: busy wait, two sources, COMPLETE gate, explicit refusal, comparison, approval gates. No training or matches.'
} finally {
    $resolved=[IO.Path]::GetFullPath($base)
    if(-not $resolved.StartsWith([IO.Path]::GetFullPath([IO.Path]::GetTempPath()))){throw 'Unsafe test cleanup'}
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
