<#
Coach 4.0 search re-tune (SPSA). Builds the re-tune engine (feature
coach4-tune: 17 search settings as Tune_* options) and the coach4-spsa
tuner, then plays short games, nudging the settings towards what wins.

The net: -Net if given. Without -Net, an unfinished run carries on with its
own net; with none, the net is the newest of trainer\overnight\BEST_NET.txt
and pack\BEST_NET.txt. A -Net other than an unfinished run's is refused, so
two runs are never half done at once. fastchess.exe and 8moves_v3.pgn: in
this folder. Progress is saved after every round in search-tune\run-<net>\,
so Ctrl+C is safe and running this again carries on. The tuner refuses to
carry on if the engine build, the net, the book, -Games, -Pairs, -TC or the
setting table changed since the run started: don't pull new code mid-run.
The tuner waits while a fastchess match or a training run is going.
Results: search-tune\run-<net>\TUNE-RESULTS.txt.

Run: RUN_SEARCH_TUNE.cmd (double-click). Options: -Games 40000 -TC 8+0.08
-Concurrency 18 -Pairs 18 -Net <quantised.bin>
#>
param(
    [int]$Games = 40000,
    [string]$TC = "8+0.08",
    [int]$Concurrency = 18,
    [int]$Pairs = 18,
    [string]$Net = ""
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $here "..\..")).Path
$build = Join-Path $here "build"
$tuneDir = Join-Path $here "search-tune"
New-Item -ItemType Directory -Force -Path $build, $tuneDir | Out-Null

# Unfinished runs: a config.txt and no "round N of N" in TUNE-RESULTS.txt.
$unfinished = @()
foreach ($d in Get-ChildItem -Path $tuneDir -Directory -Filter "run-*" -ErrorAction SilentlyContinue) {
    $cfgFile = Join-Path $d.FullName "config.txt"
    if (-not (Test-Path $cfgFile)) { continue }
    $res = Join-Path $d.FullName "TUNE-RESULTS.txt"
    $head = if (Test-Path $res) { Get-Content $res | Select-Object -First 1 } else { "" }
    if ($head -match 'round (\d+) of (\d+)' -and $Matches[1] -eq $Matches[2]) { continue }
    $runNet = (Get-Content $cfgFile | Where-Object { $_ -like "net *" } | Select-Object -First 1) -replace '^net ', ''
    $unfinished += [pscustomobject]@{ Folder = $d.FullName; Net = $runNet; Head = $head; Time = $d.LastWriteTime }
}
if ($Net) {
    $wantSha = (Get-FileHash -Algorithm SHA256 (Resolve-Path $Net).Path).Hash.ToLower()
    $others = @($unfinished | Where-Object { (Split-Path -Leaf $_.Folder) -ne ("run-" + $wantSha.Substring(0, 8)) })
    if ($others) {
        $o = $others[0]
        throw "An unfinished tune for another net is in $($o.Folder) ($($o.Net); $($o.Head)). Finish it first (run without -Net), or move that folder out of search-tune to drop it."
    }
} elseif ($unfinished) {
    $o = $unfinished | Sort-Object Time -Descending | Select-Object -First 1
    if (-not (Test-Path $o.Net -PathType Leaf)) { throw "The unfinished tune in $($o.Folder) used $($o.Net), which is missing. Put it back, or move that folder away." }
    $Net = $o.Net
    Write-Host "Carrying on the unfinished tune in $($o.Folder)." -ForegroundColor Cyan
}
if (-not $Net) {
    $choices = @()
    foreach ($f in @((Join-Path $repo "coach4\trainer\overnight\BEST_NET.txt"), (Join-Path $here "BEST_NET.txt"))) {
        if (Test-Path $f) {
            $p = (Get-Content $f | Select-Object -First 1).Trim()
            if (Test-Path $p -PathType Leaf) { $choices += [pscustomobject]@{ Path = $p; Time = (Get-Item $f).LastWriteTime } }
        }
    }
    if (-not $choices) { throw "No BEST_NET.txt found; run with -Net <quantised.bin>." }
    $Net = ($choices | Sort-Object Time -Descending | Select-Object -First 1).Path
}
$Net = (Resolve-Path $Net).Path
$netSha = (Get-FileHash -Algorithm SHA256 $Net).Hash.ToLower()
$fastchess = Join-Path $here "fastchess.exe"
$book = Join-Path $here "8moves_v3.pgn"
foreach ($f in @($fastchess, $book)) {
    if (-not (Test-Path $f -PathType Leaf)) { throw "Missing $f. Put fastchess.exe and 8moves_v3.pgn in coach4\pack." }
}
$work = Join-Path $tuneDir ("run-" + $netSha.Substring(0, 8))
New-Item -ItemType Directory -Force -Path $work | Out-Null
Start-Transcript -Path (Join-Path $work ("tune-" + (Get-Date -Format "yyyyMMdd-HHmmss") + ".log")) | Out-Null
Write-Host "Net: $Net (SHA-256 $netSha)" -ForegroundColor Cyan

# ---- Build the re-tune engine and the tuner ----
$exe = Join-Path $tuneDir "coach4-tune.exe"
$savedFlags = $env:RUSTFLAGS
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
Push-Location (Join-Path $repo "coach3")
try {
    Write-Host "Building the re-tune engine ..." -ForegroundColor Cyan
    & cargo build --release --locked --bin coach2-uci --features "coach3-corrhist,coach4-nnue,coach3-king-safety,coach4-tune" --target-dir (Join-Path $build "target-tune")
    if ($LASTEXITCODE -ne 0) { throw "Building the re-tune engine failed" }
} finally {
    Pop-Location
    $env:RUSTFLAGS = $savedFlags
}
$built = Join-Path $build "target-tune\release\coach2-uci.exe"
if (-not (Test-Path $exe) -or (Get-FileHash $built).Hash -ne (Get-FileHash $exe).Hash) { Copy-Item -Force $built $exe }
Write-Host "Building the tuner ..." -ForegroundColor Cyan
& cargo build --release --manifest-path (Join-Path $repo "coach4\spsa\Cargo.toml") --target-dir (Join-Path $build "target-spsa")
if ($LASTEXITCODE -ne 0) { throw "Building the tuner failed" }
$spsa = Join-Path $build "target-spsa\release\coach4-spsa.exe"

# ---- Settings to tune: from tune.rs (name, default, min, max, c_end) ----
$tuneRs = Get-Content -Raw (Join-Path $repo "coach3\src\coach2_search\tune.rs")
$params = [regex]::Matches($tuneRs, '\("([A-Z0-9_]+)", (-?\d+), (-?\d+), (-?\d+), ([\d.]+)\)')
if ($params.Count -lt 1) { throw "No settings found in tune.rs" }
$config = @(
    "engine $exe", "net $Net", "fastchess $fastchess", "book $book",
    "tc $TC", "concurrency $Concurrency", "pairs $Pairs", "games $Games", "hash 16", "work $work"
)
foreach ($m in $params) { $config += "param $($m.Groups[1].Value) $($m.Groups[5].Value)" }
$configPath = Join-Path $work "config.txt"
Set-Content -Path $configPath -Value $config

# ---- Keep the PC awake while tuning ----
Add-Type -Namespace CoachTune -Name Power -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern uint SetThreadExecutionState(uint flags);
'@
[CoachTune.Power]::SetThreadExecutionState([uint32]2147483648 -bor [uint32]1) | Out-Null
try {
    Write-Host "Tuning $($params.Count) settings: $Games games at $TC, $Concurrency at once. Ctrl+C is safe." -ForegroundColor Cyan
    & $spsa $configPath
} finally {
    [CoachTune.Power]::SetThreadExecutionState([uint32]2147483648) | Out-Null
    Stop-Transcript | Out-Null
}
