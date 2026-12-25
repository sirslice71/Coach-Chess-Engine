<#
Quick screen of search options, one after another, unattended (Sir, Dec 24).

Each option plays ON against OFF with the same engine: the search-audit
worktree's code with the best net built in, one thread per engine, Hash 16,
8moves_v3 openings, a fixed number of games (no SPRT, so every game counts
and the Elo figure is fair), and no 60+0.6 follow-up. One option failing
does not stop the others. Each result goes into ELO-HISTORY, in the shared
pack and in the worktree, as a "search option screen" row, and a summary of
all of them is printed at the end and saved as SCREEN-SUMMARY.txt.

Verdict per option, from its 95% range:
  promising   the whole range is above 0: worth a full SPRT next
  set aside   anything else (logged as parked, so it can be tried again)

Run (Command Prompt), after any other match has stopped:
  cd /d G:\coach4 && powershell -NoProfile -ExecutionPolicy Bypass -File coach4\pack\run_search_screen.ps1
Options: -Options MultiCut,IIR,ImprovingLMRBoth  -Games 6000  -TC 8+0.1
         -Concurrency 8  -Worktree G:\coach4-search-audit
         -BestNetFile G:\coach4\coach4\pack\BEST_NET.txt
#>
param(
    [string[]]$Options = @("MultiCut", "IIR", "ImprovingLMRBoth"),
    [int]$Games = 6000,
    [string]$TC = "8+0.1",
    [int]$Concurrency = 8,
    [string]$Worktree = "G:\coach4-search-audit",
    [string]$BestNetFile = "",
    [string]$FastChess = "",
    [string]$Book = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$inv = [Globalization.CultureInfo]::InvariantCulture
if (-not $BestNetFile) { $BestNetFile = Join-Path $here "BEST_NET.txt" }
$allNames = @("ImprovingLMR", "ImprovingLMRBoth", "ImprovingMargins", "IIR", "ProbCut", "MultiCut", "PVReductionGuard", "QuietPruningGuard")
foreach ($o in $Options) { if ($o -notin $allNames) { throw "Unknown search option: $o (allowed: $($allNames -join ', '))" } }
if ($Games -lt 2 -or $Games % 2) { throw "-Games must be an even number of 2 or more (games come in colour-swapped pairs)." }
$wtPack = Join-Path $Worktree "coach4\pack"
if (-not (Test-Path -LiteralPath (Join-Path $wtPack "run_pack.ps1"))) { throw "No search-audit worktree at $Worktree" }

function Find-File([string]$given, [string]$name) {
    if ($given) { if (Test-Path -LiteralPath $given -PathType Leaf) { return (Resolve-Path -LiteralPath $given).Path }; throw "Missing $given" }
    foreach ($p in @((Join-Path $wtPack $name), (Join-Path $here $name), (Join-Path "G:\nnue-data" $name))) {
        if (Test-Path -LiteralPath $p -PathType Leaf) { return (Resolve-Path -LiteralPath $p).Path }
    }
    throw "Could not find $name; give its path."
}
$FastChess = Find-File $FastChess "fastchess.exe"
$Book = Find-File $Book "8moves_v3.pgn"

function Wait-Idle {
    $pattern = 'deep_rescore|net_drift|label_conflicts|run_finetune|relabel|run_datagen|run_search_option|run_history_sprt|night_train|night_finetune|make_release|build_pgo|run_(pack|nnue_pack|net_vs_net|calibration|tune_check|search_tune|loss_mining|mix_test|clocklead)|overnight\.ps1'
    $idle = 0
    $said = $false
    while ($idle -lt 3) {
        $busy = @(Get-Process -Name fastchess, cargo, rustc, coach4-trainer, coach4-datagen, trainer, datagen, coach4-spsa, loss_miner, stockfish* -ErrorAction SilentlyContinue) +
            @(Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and $_.CommandLine -match $pattern })
        if ($busy.Count) {
            if ($idle -gt 0 -or -not $said) { Write-Host ("Waiting for: " + (($busy | ForEach-Object { if ($_.ProcessName) { $_.ProcessName } else { $_.Name } } | Sort-Object -Unique) -join ", ")); $said = $true }
            $idle = 0
        } else { $idle++ }
        Start-Sleep 60
    }
}

# The same lock file Codex's history and search launchers use, so none of them can start alongside.
$lock = $null
while (-not $lock) {
    try { $lock = [IO.File]::Open((Join-Path $here "history-sprt.lock"), [IO.FileMode]::OpenOrCreate, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None) }
    catch [IO.IOException] { Write-Host "Waiting for another history/search match to finish"; Start-Sleep 60 }
}
try {
    Write-Host "Waiting until nothing else has run for 3 minutes in a row ..." -ForegroundColor Cyan
    Wait-Idle
    $start = Get-Date
    Write-Host ("Starting at " + $start.ToString("HH:mm")) -ForegroundColor Cyan

    # Engine: the worktree's code with the best net built in.
    $net = (Get-Content -LiteralPath $BestNetFile -TotalCount 1).Trim().Trim('"')
    if (-not [IO.Path]::IsPathRooted($net)) { $net = Join-Path (Split-Path -Parent $BestNetFile) $net }
    $netSha = (Get-FileHash -Algorithm SHA256 -LiteralPath $net).Hash.ToLower()
    $buildDir = Join-Path $wtPack "build"
    New-Item -ItemType Directory -Force -Path $buildDir | Out-Null
    $snapshot = Join-Path $buildDir ("screen-net-" + $netSha.Substring(0, 12) + ".bin")
    Copy-Item -LiteralPath $net -Destination $snapshot -Force
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $snapshot).Hash.ToLower() -ne $netSha) { throw "The best net changed while it was copied." }
    $commit = (& git -C $Worktree rev-parse HEAD).Trim()
    Write-Host "Engine source: $Worktree at $commit; net $net (SHA-256 $netSha)"
    $flags = $env:RUSTFLAGS; $evalFile = $env:COACH4_EVALFILE
    try {
        $env:RUSTFLAGS = "-C target-cpu=x86-64-v3"; $env:COACH4_EVALFILE = $snapshot
        & cargo build --release --locked --manifest-path (Join-Path $Worktree "coach3\Cargo.toml") --no-default-features `
            --features "coach3-corrhist,coach3-king-safety,coach4-nnue-embed" --bin coach2-uci --target-dir (Join-Path $buildDir "screen-target") | Out-Host
        if ($LASTEXITCODE -ne 0) { throw "Engine build failed" }
    } finally { $env:RUSTFLAGS = $flags; $env:COACH4_EVALFILE = $evalFile }
    $exe = Join-Path $buildDir ("coach4-screen-" + $netSha.Substring(0, 12) + ".exe")
    Copy-Item -LiteralPath (Join-Path $buildDir "screen-target\release\coach2-uci.exe") -Destination $exe -Force
    $probe = ((@("uci", "setoption name EvalFile value <embedded>", "isready", "quit", "") -join [char]10) | & $exe 2>&1 | Out-String)
    if ($probe -notmatch "EvalFile <embedded> loaded:") { throw "The built-in best net did not load:`n$probe" }
    foreach ($n in $allNames) { if ($probe -notmatch "option name $n type check default false") { throw "The engine lacks the default-off option $n" } }
    Write-Host (($probe -split "`n" | Where-Object { $_ -match "EvalFile <embedded> loaded" }) -join "") -ForegroundColor Green

    $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
    $root = Join-Path $wtPack ("matches\screen-" + $stamp)
    New-Item -ItemType Directory -Force -Path $root | Out-Null
    $tcTag = $TC.Replace("+", "p").Replace(".", "")
    $off = ($allNames | ForEach-Object { "$_=false" }) -join ";"
    $results = @()
    foreach ($o in $Options) {
        $tag = "screen-" + $o.ToLower() + "-" + $stamp
        $row = [ordered]@{ Option = $o; Games = ""; Score = ""; Elo = ""; Verdict = "failed"; Folder = (Join-Path $root "$($tag)_$tcTag") }
        try {
            Write-Host ""
            Write-Host ("=== $o ON against OFF: $Games games at $TC, started " + (Get-Date -Format "HH:mm") + " ===") -ForegroundColor Cyan
            $on = ($allNames | ForEach-Object { if ($_ -eq $o) { "$_=true" } else { "$_=false" } }) -join ";"
            & (Join-Path $wtPack "run_pack.ps1") -TC $TC -CandidateExe $exe -BaselineExe $exe -CandidateName "$o-on" -BaselineName "search-options-off" `
                -CandidateOption $on -BaselineOption $off -Tag $tag -OutRoot $root -Concurrency $Concurrency -Pairs ($Games / 2) -Sprt "" `
                -FastChess $FastChess -Book $Book -Unattended
            $summary = Join-Path $row.Folder "SUMMARY.txt"
            if (-not (Test-Path -LiteralPath $summary)) { throw "No SUMMARY.txt in $($row.Folder)" }
            $text = Get-Content -Raw -LiteralPath $summary
            $g = [regex]::Match($text, '(?m)^Games: (\d+), \S+ score ([\d.]+)%')
            $e = [regex]::Match($text, '(?m)^\s*Elo: (-?[\d.]+) \+/- ([\d.]+)')
            if (-not ($g.Success -and $e.Success)) { throw "Could not read the result in $summary" }
            $elo = [double]::Parse($e.Groups[1].Value, $inv); $err = [double]::Parse($e.Groups[2].Value, $inv)
            $row.Games = $g.Groups[1].Value; $row.Score = $g.Groups[2].Value + "%"
            $row.Elo = "{0} +/- {1}" -f $e.Groups[1].Value, $e.Groups[2].Value
            $row.Verdict = if ($elo - $err -gt 0) { "promising" } else { "set aside" }
            if ([int]$row.Games -lt $Games) { $row.Verdict += " (only $($row.Games) of $Games games)" }
            $status = if ($row.Verdict -like "promising*") { "screen: promising" } else { "parked (screen)" }
            foreach ($h in @((Join-Path $here "history"), (Join-Path $wtPack "history")) | Select-Object -Unique) {
                if (Test-Path -LiteralPath $h) {
                    & (Join-Path $here "elo_history.ps1") -AddRow -HistoryDir $h -Id "$($tag)_$tcTag" -Kind "search option screen" `
                        -What "$o ON" -Baseline "same exe, all search options OFF" -TC $TC -Games $row.Games -Score $row.Score `
                        -EloText $row.Elo -Verdict "screen $($row.Verdict) (fixed $Games games, no SPRT)" -Status $status `
                        -Note "net $($netSha.Substring(0, 8)); source $($commit.Substring(0, 7)); $($row.Folder)" -Quiet
                }
            }
        } catch {
            $row.Verdict = "failed: " + $_.Exception.Message
            Write-Host "$o did not finish: $($_.Exception.Message). Going on with the next option." -ForegroundColor Red
        }
        $results += [pscustomobject]$row
    }

    $lines = @("Search option screen, $TC, $Games games each, ON against OFF, net $($netSha.Substring(0, 8)), source $($commit.Substring(0, 7))",
        ("Started " + $start.ToString("yyyy-MM-dd HH:mm") + ", finished " + (Get-Date -Format "yyyy-MM-dd HH:mm")),
        "promising = the whole 95% range is above 0 (worth a full SPRT); set aside = logged as parked", "")
    $lines += ($results | Format-Table -AutoSize Option, Games, Score, Elo, Verdict | Out-String -Width 200).TrimEnd()
    $lines | Set-Content -LiteralPath (Join-Path $root "SCREEN-SUMMARY.txt")
    Write-Host ""
    $lines | ForEach-Object { Write-Host $_ }
    Write-Host ""
    Write-Host "Saved: $(Join-Path $root 'SCREEN-SUMMARY.txt')" -ForegroundColor Cyan
} finally { $lock.Dispose() }
