# One fixed 4 vs 1 screen. Two games use at most 10 search threads on the i7-12700. The shared best-net pointer is read only.
param([ValidateRange(1,1073741823)][int]$Pairs = 500)
$games = 2 * $Pairs
$ErrorActionPreference = 'Stop'
$shared = 'G:\coach4\coach4\pack'
$repo = (Resolve-Path "$PSScriptRoot\..\..").Path
$tag = 'smp4-vs-1-' + (Get-Date -Format yyyyMMdd-HHmmss)
$build = "$PSScriptRoot\build\$tag"
$snapshot = "$build\best.bin"

function Build-Engine([string]$rev, [string]$name) {
    $dir = "$build\$name"
    New-Item -ItemType Directory -Path $dir | Out-Null
    & git -C $repo archive --format=tar -o "$dir\src.tar" $rev coach3
    if ($LASTEXITCODE) { throw "Cannot export $rev" }
    & tar -xf "$dir\src.tar" -C $dir
    if ($LASTEXITCODE) { throw "Cannot unpack $rev" }
    & cargo build --locked --release --manifest-path "$dir\coach3\Cargo.toml" --features coach4-nnue-embed --bin coach2-uci --target-dir "$dir\target" | Out-Host
    if ($LASTEXITCODE) { throw "Build failed for $rev" }
    $exe = "$dir\target\release\coach2-uci.exe"
    $probe = & (Join-Path $PSScriptRoot 'uci_probe.ps1') -Engine $exe -Mode coach -Net '<embedded>'
    if ($LASTEXITCODE -or $probe -notlike '*EvalFile <embedded> loaded: (768 -> 2048)*') { throw "Embedded net failed for $rev" }
    if ($probe -notlike '*option name Threads type spin default 1 min 1 max 64*') { throw "Missing Threads support" }
    return $exe
}

function Wait-Idle {
    $pattern = 'deep_rescore|net_drift|label_conflicts|run_finetune|relabel|run_datagen|run_search|run_history_sprt|night_train|night_finetune|make_release|build_pgo|run_(pack|nnue_pack|net_vs_net|calibration|tune_check|search_tune|loss_mining|mix_test|clocklead)|overnight\.ps1'
    $timer = [Diagnostics.Stopwatch]::new()
    while ($true) {
        $busy = @(Get-Process -Name fastchess,cutechess-cli,cargo,rustc,coach4-trainer,coach4-datagen,trainer,datagen,coach4-spsa,loss_miner,stockfish* -ErrorAction SilentlyContinue) +
            @(Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and $_.CommandLine -match $pattern })
        if ($busy.Count) { $timer.Reset() }
        elseif (-not $timer.IsRunning) { $timer.Start() }
        elseif ($timer.Elapsed.TotalSeconds -ge 180) { return }
        Start-Sleep 5
    }
}

$lockPath = "$shared\history-sprt.lock"
Write-Host "Planned: $games games ($Pairs pairs), 4 vs 1 threads, 8+0.1, concurrency 2. No promotion."
Write-Host "Waiting for shared history lock $lockPath. The nonstop loop holds it until the loop stops."
$lock = $null
while (-not $lock) {
    try { $lock = [IO.File]::Open($lockPath, 'OpenOrCreate', 'ReadWrite', 'None') }
    catch [IO.IOException] { if (($_.Exception.HResult -band 65535) -ne 32) { throw }; Start-Sleep 10 }
}
$flags = $env:RUSTFLAGS
$previous = $env:COACH4_EVALFILE
try {
    Write-Host 'Waiting for three consecutive idle minutes before building the shared engine'
    Wait-Idle
    $candidate = (& git -C $repo rev-parse --verify HEAD).Trim()
    if ($LASTEXITCODE) { throw 'Cannot resolve SMP checkout' }
    $net = (Get-Content "$shared\BEST_NET.txt" -TotalCount 1).Trim().Trim('"')
    if (-not [IO.Path]::IsPathRooted($net)) { $net = Join-Path $shared $net }
    New-Item -ItemType Directory -Path $build | Out-Null
    $sha = (Get-FileHash -LiteralPath $net -Algorithm SHA256).Hash.ToLowerInvariant()
    Copy-Item -LiteralPath $net -Destination $snapshot
    $bytes = (Get-Item -LiteralPath $snapshot).Length
    $plain = 2 * (771 * 2048 + 1)
    if ($bytes -ne $plain -and $bytes -ne (64 * [math]::Ceiling($plain / 64))) {
        throw "Expected a plain 2048-wide net, got $bytes bytes from $net"
    }
    if ((Get-FileHash $snapshot -Algorithm SHA256).Hash -ne $sha) { throw 'The selected net changed during the snapshot. Stopping.' }
    $env:COACH4_EVALFILE = $snapshot
    $env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
    $exe = Build-Engine $candidate 'smp'
    $root = "$PSScriptRoot\matches"
    $id = "$($tag)_8p01"
    "smp=$candidate","threads=4 vs 1","net=$sha","pairs=$Pairs" | Set-Content "$build\sources.txt"
    $params = @{
        TC='8+0.1'; Pairs=$Pairs; Concurrency=2; Unattended=$true; Tag=$tag; OutRoot=$root
        CandidateExe=$exe; BaselineExe=$exe; CandidateName="smp4-$($candidate.Substring(0,7))"; BaselineName="smp1-$($candidate.Substring(0,7))"
        CandidateOption='Threads=4'; BaselineOption='Threads=1'; FastChess="$shared\fastchess.exe"; Book="$shared\8moves_v3.pgn"
    }
    & "$PSScriptRoot\run_pack.ps1" @params
    $summary = Get-Content "$root\$id\SUMMARY.txt" -Raw
    if ($summary -notmatch "(?m)^Games: $games,") { throw "Incomplete match in $root\$id" }
    & "$PSScriptRoot\elo_history.ps1" -HistoryDir "$shared\history" -FromMatch "$root\$id" -Quiet
    if (-not (Import-Csv "$shared\history\ELO-HISTORY.csv" | Where-Object Id -eq $id)) { throw "History missing $id" }
} finally {
    $env:RUSTFLAGS = $flags
    $env:COACH4_EVALFILE = $previous
    $lock.Dispose()
}
