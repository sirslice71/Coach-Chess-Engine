$ErrorActionPreference='Stop'
Import-Module "$PSScriptRoot/PackSprt.psm1" -Force
function Assert($condition,$message){if(-not $condition){throw $message}}
Assert ((Get-CoachSprtSpec '10+0.1').Elo1 -eq 5) '10s bounds'
Assert ((Get-CoachSprtSpec '60+0.6').Elo1 -eq 3) '60s bounds'
Assert ((Get-CoachSprtArgs (Get-CoachSprtSpec '10+0.1')) -contains 'model=logistic') 'regular-Elo scale'
$temp=Join-Path ([IO.Path]::GetTempPath()) ('coach-sprt-tests-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temp | Out-Null
$log=Join-Path $temp 'match.log';$events=Join-Path $temp 'events.ndjson'
$count=0
foreach($case in @(
    @{games=12; points=8; reason='sprt_h1'; expected='PASS'},
    @{games=12; points=4; reason='sprt_h0'; expected='REJECT'},
    @{games=1500; points=760; reason='completed'; expected='INCONCLUSIVE'},
    @{games=1500; points=750; reason='completed'; expected='INCONCLUSIVE'},
    @{games=12; points=8; reason='interrupted'; expected='INCOMPLETE'}
)){
    $pct=100*$case.points/$case.games
    @("Games: $($case.games), Wins: 0, Losses: 0, Draws: 0, Points: $($case.points) ($pct%)",
      'Elo: +1.0 +/- 20.0, nElo: +1.0 +/- 20.0','Ptnml(0-2): [0, 1, 2, 1, 0]',
      'LLR: 0.00 (0%) (-2.94, 2.94) [0.00, 5.00]',
      'SPRT ([0.00, 5.00]) completed - H1 was accepted') | Set-Content $log
    @{event='tournament_finished';reason=$case.reason;resumable=$false} | ConvertTo-Json -Compress | Set-Content $events
    $summary=Get-CoachPackSummary $log $events 1500 $true
    Assert ($summary.Verdict -eq $case.expected) "Wrong verdict $($case.reason): $($summary.Verdict)"
    Assert ($summary.ReleaseScoreGate -eq ($case.games -eq 1500 -and $case.points -gt 750)) 'release computed score gate'
    $count++
}
Write-Output "SPRT_POLICY_TESTS $count passed; cap cannot be accepted from misleading console H1 text"
