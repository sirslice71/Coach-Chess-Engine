# SpReadJson closes the shared read/delete stream before parsing.
$script:lcSnapshots = @{}
$script:lcStarted = [datetime]::UtcNow
function Read-LcSnapshot($Path, $Valid) {
    try {
        $obj = SpReadJson $Path
        if ($obj -is [pscustomobject] -and (& $Valid $obj)) { $script:lcSnapshots[$Path] = $obj }
    } catch { }
    return $script:lcSnapshots[$Path]
}

function Get-LcDirs($Path) {
    try { return ([IO.DirectoryInfo]::new($Path)).GetDirectories("run-loop-*-leela-v2-raw400") }
    catch { return }
}

function Get-LcLabels($Root, [datetime]$Now) {
    $out = SpJoin $Root "selfplay-lc0"
    $sources = @(Get-LcDirs (SpJoin $Root "selfplay-relabel"))
    $pending = @(Get-LcDirs (SpJoin $out ".pending"))
    $published = @(Get-LcDirs $out)
    $latest = $null
    $first = $null
    $recent = 0
    $remaining = 0
    $known = $true
    $unfinished = $false
    $items = foreach ($cycle in 19,17,16) {
        $pattern = "run-loop-{0:000000}-*-leela-v2-raw400" -f $cycle
        $dir = $pending | Where-Object Name -like $pattern | Select-Object -First 1
        $dest = $published | Where-Object Name -like $pattern | Select-Object -First 1
        $source = $sources | Where-Object Name -like $pattern | Select-Object -First 1
        $finished = $dest -and [IO.File]::Exists((SpJoin $dest.FullName "COMPLETE"))
        $total = $null
        $done = 0
        $manifest = $null
        if ($dir) {
            $manifest = Read-LcSnapshot (SpJoin $dir.FullName "source.json") {
                param($x) $x.positions -gt 0 -and $x.blockSize -gt 0
            }
        }
        if ($manifest) {
            $total = [long]$manifest.positions
            $block = [long]$manifest.blockSize
            # GetFiles materializes directory metadata only, including mtimes.
            # Count aligned block offsets once and clip the last block.
            $seen = @{}
            try { $files = $dir.GetFiles("q-*.json") } catch { $files = @() }
            foreach ($f in $files) {
                if ($f.Name -notmatch '^q-([0-9]{1,10})\.json$') { continue }
                $offset = [long]$Matches[1]
                if ($offset -ge $total -or $offset % $block -or $seen.ContainsKey($offset)) { continue }
                $seen[$offset] = 1
                $size = [math]::Min($block,($total-$offset))
                $done += $size
                $stamp = $f.LastWriteTimeUtc
                if (!$latest -or $stamp -gt $latest) { $latest = $stamp }
                if (!$first -or $stamp -lt $first) { $first = $stamp; $firstSize = $size }
                if ($stamp -gt $Now.AddMinutes(-10)) { $recent += $size }
            }
        }
        if (!$total) {
            foreach ($statsDir in @($dest,$source)) {
                if (!$statsDir) { continue }
                $stats = Read-LcSnapshot (SpJoin $statsDir.FullName "stats.json") { param($x) $x.positions -gt 0 }
                if ($stats.positions) { $total = $stats.positions; break }
            }
        }
        if ($finished) { $phase = "finished"; $done = $total }
        else {
            $unfinished = $true
            $phase = if ($manifest) { "labeling" } else { "waiting" }
            if ($total) { $remaining += $total - $done } else { $known = $false }
        }
        @{ cycle=$cycle; phase=$phase; rows=$done; total=$total }
    }
    $rate = $null
    $eta = $null
    $age = ($Now - $(if ($latest) { $latest } else { $script:lcStarted })).TotalSeconds
    if ($first) {
        $span = ($Now - $first).TotalSeconds
        if ($span -lt 600) { $recent -= $firstSize } else { $span = 600 }
        if ($span -gt 0 -and $recent -ge 0) { $rate = [math]::Round($recent/$span,2) }
        if ($known -and $rate -gt 0 -and $unfinished -and $age -lt 300) {
            $eta = [math]::Ceiling($remaining/$rate)
        }
    }
    return @{ pools=$items; rate=$rate; secondsLeft=$eta; stalled=($unfinished -and $age -ge 300) }
}

function Get-LcPanels($Root) {
    $labels = Get-LcLabels $Root ([datetime]::UtcNow)
    $trial = SpJoin $Root "coach4-lc0-train"
    $state = Read-LcSnapshot (SpJoin $trial "loop-state.json") {
        param($x) $x.stage -and $x.recipe.name -and $x.records -is [array]
    }
    $status = Read-LcSnapshot (SpJoin $trial "trial-status.json") {
        param($x) $x.stage -and $x.progress -is [pscustomobject]
    }
    $file = SpJoin $Root "lc0-speed.json"
    $speed = $null
    if ([IO.File]::Exists($file)) {
        $report = Read-LcSnapshot $file { param($x) $x.results -is [array] }
        if ($report) {
            $speed = @($report.results | Select-Object id,positionsPerSecond,rmsPP,clear,error)
        }
    }
    $paused = [IO.File]::Exists((SpJoin $Root "coach4-loop" "STOP_LOOP"))
    # Leave checkpoint manifests, per-row Q values and hashes out of data.js.
    $records = @()
    if ($state) {
        $records = @($state.records | Select-Object recipe,decision,lastResults)
        $state = $state | Select-Object stage,recipe,decision,lastResults,matchNumber,winner,currentBest,best,checkpoint,progress
    }
    if ($status) { $status = $status | Select-Object stage,recipe,matchNumber,progress,bestNet,lastResults }
    return @{labels=$labels; state=$state; records=$records; status=$status; speed=$speed; paused=$paused}
}
