param($Work)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../selfplay_common.ps1')
. (Join-Path $PSScriptRoot '../lc0_status.ps1')
$root = Join-Path $Work 'telemetry'
function Put($file,$text) {
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))
    [IO.File]::WriteAllText($file,$text)
}
function Check($valid,$why) { if (!$valid) { throw $why } }
function Snapshot($name) {
    $x = Get-LcPanels $root
    Put (Join-Path $Work "$name.json") (ConvertTo-Json $x -Depth 10 -Compress)
}
$now = [datetime]::UtcNow
$x = Get-LcPanels $root
Check (!$x.state -and !$x.status -and $null -eq $x.speed -and ($x.labels.pools.phase -join ',') -eq 'waiting,waiting,waiting') 'empty'
Snapshot 'empty'
$base = SpJoin $root 'selfplay-lc0'
foreach ($n in (19,17,16)) {
    $name = "run-loop-0000$n-ft3-leela-v2-raw400"
    Put (SpJoin $root 'selfplay-relabel' $name 'stats.json') '{"positions":750000}'
    if ($n -eq 16) { continue }
    $pending = SpJoin $base '.pending' $name
    Put (SpJoin $pending 'source.json') '{"positions":750000,"blockSize":512}'
    if ($n -eq 19) { Put (SpJoin $base $name 'COMPLETE') 'ok' }
}
foreach ($i in 0..24) {
    $file = SpJoin $pending ("q-{0:0000000000}.json" -f ($i*512))
    Put $file 'not JSON. Only the file name counts.'
    [IO.File]::SetLastWriteTimeUtc($file,$now.AddSeconds(-601+24*$i))
}
Put (SpJoin $pending 'q-0000012800.json.tmp') 'partial'
Put (SpJoin $pending 'q-0000000001.json') 'misaligned'
$held = [IO.File]::Open($file,'Open','Read','None')
try { $x = Get-LcLabels $root $now } finally { $held.Dispose() }
Check (($x.pools.phase -join ',') -eq 'finished,labeling,waiting') 'three states'
Check ($x.pools[1].rows -eq 12800 -and $x.rate -eq 20.48 -and $x.secondsLeft -eq [math]::Ceiling(1487200/20.48)) 'rate and all-pool ETA'
$x = Get-LcLabels $root $now.AddMinutes(5)
Check ($x.stalled -and !$x.secondsLeft) 'stall'
Snapshot 'active'
Put (SpJoin $pending 'source.json') '{'
Check ((Get-LcPanels $root).labels.pools[1].rows -eq 12800) 'manifest caching'
Put (SpJoin $pending 'source.json') '{"positions":12799,"blockSize":512}'
Check ((Get-LcPanels $root).labels.pools[1].rows -eq 12799) 'last partial block'
Put (SpJoin $pending 'source.json') '{"positions":750000,"blockSize":512}'
foreach ($n in 17,16) { Put (SpJoin $base "run-loop-0000$n-ft3-leela-v2-raw400" 'COMPLETE') 'ok' }
Check (!(Get-LcLabels $root $now.AddHours(1)).stalled) 'finished stall'
$trial = SpJoin $root 'coach4-lc0-train'
$state = SpJoin $trial 'loop-state.json'
$status = SpJoin $trial 'trial-status.json'
$speed = SpJoin $root 'lc0-speed.json'
Put (SpJoin $root 'coach4-loop' 'STOP_LOOP') ''
Put $state '{"stage":"match","recipe":{"name":"sf-control"},"matchNumber":2,"lastResults":{"match":{"games":4000,"elo":7.56,"error":7.95,"llr":1.63}},"records":[{"recipe":{"name":"lc0"},"decision":"promote","lastResults":{"match":{"games":4000,"elo":9.21,"error":7.70,"llr":2.61},"confirm":{"games":4000,"elo":4.27,"error":7.68,"llr":-0.32},"combined":{"games":8000,"elo":6.74,"error":5.44,"llr":2.29}}},{"recipe":{"name":"lc0-score"},"decision":"decline","lastResults":{"match":{"games":3358,"elo":-4.14,"error":8.65,"llr":-3.01}}}]}'
Put $status '{"stage":"train","recipe":{"name":"sf-control"},"progress":{"superbatch":4}}'
Put $speed '{"results":[{"id":"cuda-b64-n100","error":"Out of memory"},{"id":"cuda-fp16-b8-n100","positionsPerSecond":20.89,"rmsPP":2.6545,"clear":true,"qWhite":[0.1]},{"id":"cuda-auto-b32-n100","positionsPerSecond":23.5,"rmsPP":2.83,"clear":true},{"id":"cuda-b8-n25","positionsPerSecond":48.13,"rmsPP":4.23,"clear":false},{"id":"cuda-fp16-b16-n50","positionsPerSecond":34.51,"rmsPP":3.06,"clear":true}]}'
# Inject a rename at the exact point the real helper has opened its stream.
Put "$status.new" '{"stage":"match","recipe":{"name":"sf-control"},"matchNumber":2,"progress":{"stats":{"new vs best":{"penta_LL":73,"penta_LD":244,"penta_WL":211,"penta_DD":230,"penta_WD":307,"penta_WW":91}}}}'
$body = (Get-Command SpReadText).ScriptBlock.ToString()
$injected = $body.Replace('try { $sr', 'try { [IO.File]::Replace("$file.new",$file,"$file.old"); $sr')
$old = & ([scriptblock]::Create($injected)) $status
Check (($old | ConvertFrom-Json).stage -eq 'train') 'replacement during read'
$x = Get-LcPanels $root
Check ($x.status.stage -eq 'match' -and $x.state.matchNumber -eq 2 -and $x.records.Count -eq 2 -and $x.speed.Count -eq 5 -and !$x.speed[1].qWhite) 'trial data'
Check ($x.labels.pools[2].rows -eq 750000) 'published total via source'
Snapshot 'playing'
foreach ($f in $status,$state,$speed) { Put $f '{"partial":' }
$x = Get-LcPanels $root
Check ($x.status.stage -eq 'match' -and $x.state.matchNumber -eq 2 -and $x.speed.Count -eq 5) 'last good values'
[IO.File]::Delete($speed)
Check ($null -eq (Get-LcPanels $root).speed) 'hidden speed panel'
if ($env:OS -eq 'Windows_NT') { Check (Test-ProtectedData 'G:\nnue-data') 'read-only guard' }
