# Run only on a hosted Windows runner. Real UCI probe, stubbed build and pack.
$ErrorActionPreference='Stop'
$pack=Join-Path $PSScriptRoot '../pack'
$net=(Resolve-Path ./release-net.bin).Path
$old=[Console]::InputEncoding
try {
    [Console]::InputEncoding=[Text.UTF8Encoding]::new($false)
    $text=& "$pack/uci_probe.ps1" -Engine (Resolve-Path ./speed-uci.exe).Path -Mode coach -Net $net
    if ($text -notmatch 'loaded: \(768 -> 2048\)' -or $text -notmatch 'readyok') { throw 'Probe failed' }
} finally { [Console]::InputEncoding=$old }
foreach ($pairs in 500,7) {
    $dir=Join-Path $env:RUNNER_TEMP "smp test $pairs"
    $fixture=Join-Path $dir 'coach4/pack'
    New-Item -ItemType Directory -Force "$fixture/history" | Out-Null
    Set-Content "$fixture/BEST_NET.txt" $net
    $script=Get-Content "$pack/run_smp.ps1" -Raw
    $script=$script.Replace('G:\coach4\coach4\pack',$fixture)
    $script=$script.Substring(0,$script.IndexOf('function Build-Engine'))+
        'function Build-Engine { "fixture" }; function Wait-Idle { };'+
        $script.Substring($script.IndexOf('$lockPath ='))
    $script=$script.Replace('(& git -C $repo rev-parse --verify HEAD)',"'0123456789'")
    Set-Content "$fixture/run_smp.ps1" $script
    @'
param($Pairs,$Tag,$OutRoot,$Concurrency,$CandidateOption,$BaselineOption)
if ($Concurrency -ne 2 -or $CandidateOption -ne 'Threads=4' -or $BaselineOption -ne 'Threads=1') { throw 'settings' }
$folder=Join-Path $OutRoot ($Tag+'_8p01')
New-Item -ItemType Directory -Force $folder | Out-Null
Set-Content "$folder/SUMMARY.txt" "Games: $(2*$Pairs), done"
'@ | Set-Content "$fixture/run_pack.ps1"
    @'
param($HistoryDir,$FromMatch,[switch]$Quiet)
Set-Content "$HistoryDir/ELO-HISTORY.csv" @('Id',(Split-Path -Leaf $FromMatch))
'@ | Set-Content "$fixture/elo_history.ps1"
    $opts=@{}
    if ($pairs -ne 500) { $opts.Pairs=$pairs }
    & "$fixture/run_smp.ps1" @opts
    if ((Get-Content "$fixture/matches/*/SUMMARY.txt") -ne "Games: $(2*$pairs), done") { throw 'Wrong game count' }
}
