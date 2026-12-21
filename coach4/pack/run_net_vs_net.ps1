<#
Coach 4.0 net-against-net pack: a new net against the current best net, both
played by the same Coach engine from this branch (feature coach4-nnue,
x86-64-v3, no PGO), so the net is the only difference.

The current best net is kept in nets\ next to this script and named in
BEST_NET.txt. The first time, the script asks which net is the best (the
first net, for example checkpoints\coach4-768x256-40\quantised.bin) and keeps
a copy. When the new net passes, it offers to make it the new best.

Rules: fastchess, 8moves_v3 in random order, Hash 16, OpeningVariety off,
18 games at once, at most 750 opening pairs (1,500 games), with an SPRT of
elo0=0 elo1=10 (normalized Elo, 5% error each way) that stops as soon as it
decides. Without a decision at the cap the result is UNDECIDED, which is not
a pass. With -NoSprt, the 3.x rule applies: over 50% pass, 48 to 50% near
miss, under 48% reject.

Run: drag the new net's quantised.bin onto RUN_NET_VS_BEST_10s.cmd (10+0.1)
or RUN_NET_VS_BEST_60s.cmd (60+0.6), or from PowerShell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\run_net_vs_net.ps1 -New C:\path\quantised.bin -TC 10+0.1
Options: -Old <net>  -Concurrency 18  -Pairs 750  -Sprt "elo0=0 elo1=10 alpha=0.05 beta=0.05"
         -NoSprt  -FastChess <path>  -Book <path>  -SkipCheck  -SkipBuild
#>
param(
    [string]$New = "",
    [string]$Old = "",
    [string]$TC = "10+0.1",
    [int]$Concurrency = 18,
    [int]$Pairs = 750,
    [string]$Sprt = "elo0=0 elo1=10 alpha=0.05 beta=0.05",
    [switch]$NoSprt,
    [switch]$NoPromote,
    [string]$Tag = "",
    [switch]$Unattended,
    [string]$FastChess = "",
    [string]$Book = "",
    [switch]$SkipCheck,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $here "..\..")).Path
$build = Join-Path $here "build"
$nets = Join-Path $here "nets"
$bestFile = Join-Path $here "BEST_NET.txt"
New-Item -ItemType Directory -Force -Path $build, $nets | Out-Null

function Ask-Net([string]$given, [string]$question) {
    $path = $given
    while (-not $path -or -not (Test-Path $path -PathType Leaf)) {
        if ($path) { Write-Host "Not found: $path" -ForegroundColor Red }
        $path = (Read-Host $question).Trim().Trim('"')
    }
    return (Resolve-Path $path).Path
}

function Get-Sha([string]$path) {
    return (Get-FileHash -Algorithm SHA256 $path).Hash.ToLower()
}

# Keeps a copy in nets\ so a later training run cannot overwrite it.
function Keep-Net([string]$path, [string]$sha) {
    $copy = Join-Path $nets ("net-" + $sha.Substring(0, 12) + ".bin")
    if (-not (Test-Path $copy)) { Copy-Item $path $copy }
    return $copy
}

function Set-Best([string]$path, [string]$sha, [string]$note) {
    Set-Content -Path $bestFile -Value @($path, "SHA-256: $sha", $note)
    Write-Host "Best net is now $path" -ForegroundColor Green
}

$New = Ask-Net $New "Where is the new net (quantised.bin)? Paste its full path"
$newSha = Get-Sha $New
if (-not $Old -and (Test-Path $bestFile)) {
    $Old = (Get-Content $bestFile | Select-Object -First 1).Trim()
    if ($Old -and -not (Test-Path $Old -PathType Leaf)) {
        Write-Host "BEST_NET.txt names $Old, which is missing." -ForegroundColor Red
        $Old = ""
    }
}
$firstBest = -not $Old
$Old = Ask-Net $Old "Which net is the current best (for example the first net's quantised.bin)? Paste its full path"
$oldSha = Get-Sha $Old
if ($newSha -eq $oldSha) { throw "The new net and the best net are the same file (SHA-256 $newSha)." }
$newCopy = Keep-Net $New $newSha
$oldCopy = Keep-Net $Old $oldSha
if (-not $NoPromote -and ($firstBest -or -not (Test-Path $bestFile))) { Set-Best $oldCopy $oldSha "First best: $Old" }
$newTag = $newSha.Substring(0, 8)
$oldTag = $oldSha.Substring(0, 8)
Write-Host "New:  $New (SHA-256 $newSha)" -ForegroundColor Cyan
Write-Host "Best: $Old (SHA-256 $oldSha)" -ForegroundColor Cyan

$exe = Join-Path $here "coach4-nnue.exe"
if (-not $SkipBuild -or -not (Test-Path $exe)) {
    Write-Host "Building the NNUE engine from this branch ..." -ForegroundColor Cyan
    $savedFlags = $env:RUSTFLAGS
    $env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
    Push-Location (Join-Path $repo "coach3")
    try {
        & cargo build --release --locked --bin coach2-uci --features "coach3-corrhist,coach4-nnue" --target-dir (Join-Path $build "target-nnue")
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    } finally {
        Pop-Location
        $env:RUSTFLAGS = $savedFlags
    }
    Copy-Item -Force (Join-Path $build "target-nnue\release\coach2-uci.exe") $exe
}

# Both nets must load before any game is played.
foreach ($net in @($newCopy, $oldCopy)) {
    $probe = "uci`nsetoption name EvalFile value $net`nisready`nquit`n" | & $exe 2>&1 | Out-String
    if ($probe -notmatch "EvalFile .* loaded") {
        Write-Host $probe
        throw "Coach did not load $net"
    }
    ($probe -split "`n" | Where-Object { $_ -match "EvalFile" }) | ForEach-Object { Write-Host $_.Trim() -ForegroundColor Green }
}

if(-not $Tag){$Tag = "net_$($newTag)_vs_$($oldTag)"}
if($Tag -notmatch '^[a-zA-Z0-9_-]+
$sprtArg = if ($NoSprt) { "" } else { $Sprt }
& (Join-Path $here "run_pack.ps1") -TC $TC `
    -CandidateExe "coach4-nnue.exe" -CandidateName "new-$newTag" -CandidateOption "EvalFile=$newCopy" `
    -BaselineExe "coach4-nnue.exe" -BaselineName "best-$oldTag" -BaselineOption "EvalFile=$oldCopy" `
    -Tag $tag -Concurrency $Concurrency -Pairs $Pairs -Sprt $sprtArg `
    -FastChess $FastChess -Book $Book -SkipCheck:$SkipCheck -Unattended:$Unattended

$tcTag = $TC.Replace("+", "p").Replace(".", "")
$summary = Join-Path $here "matches\$($tag)_$tcTag\SUMMARY.txt"
if (-not $NoPromote -and (Test-Path $summary) -and ((Get-Content $summary) -match "^PASS")) {
    $currentBest = $oldSha
    if (Test-Path $bestFile) {
        $bestLine = Get-Content $bestFile | Where-Object { $_ -match '^SHA-256: ([0-9a-f]{64})' } | Select-Object -First 1
        if ($bestLine) { $currentBest = ($bestLine -replace '^SHA-256: ', '').Trim() }
    }
    if ($currentBest -ne $oldSha) {
        Write-Host "The new net passed against $Old, which is not the best net in BEST_NET.txt," -ForegroundColor Yellow
        Write-Host "so it was not offered as the new best. Play it against the best net to promote it." -ForegroundColor Yellow
    } else {
        $ans = Read-Host "The new net passed. Make it the best net for the next test? (Y/n)"
        if ($ans -notmatch '^[Nn]') {
            Set-Best $newCopy $newSha "Passed $tag at $TC on $(Get-Date -Format 'yyyy-MM-dd')"
            try { & (Join-Path $here "elo_history.ps1") -Kept -Id "$($tag)_$tcTag" -Note "promoted after this net-vs-net pack" }
            catch { Write-Host "The Elo history was not updated: $($_.Exception.Message)" -ForegroundColor Yellow }
        }
    }
}
){throw 'Invalid pack tag'}
$tag=$Tag
$sprtArg = if ($NoSprt) { "" } else { $Sprt }
& (Join-Path $here "run_pack.ps1") -TC $TC `
    -CandidateExe "coach4-nnue.exe" -CandidateName "new-$newTag" -CandidateOption "EvalFile=$newCopy" `
    -BaselineExe "coach4-nnue.exe" -BaselineName "best-$oldTag" -BaselineOption "EvalFile=$oldCopy" `
    -Tag $tag -Concurrency $Concurrency -Pairs $Pairs -Sprt $sprtArg `
    -FastChess $FastChess -Book $Book -SkipCheck:$SkipCheck

$tcTag = $TC.Replace("+", "p").Replace(".", "")
$summary = Join-Path $here "matches\$($tag)_$tcTag\SUMMARY.txt"
if (-not $NoPromote -and (Test-Path $summary) -and ((Get-Content $summary) -match "^PASS")) {
    $currentBest = $oldSha
    if (Test-Path $bestFile) {
        $bestLine = Get-Content $bestFile | Where-Object { $_ -match '^SHA-256: ([0-9a-f]{64})' } | Select-Object -First 1
        if ($bestLine) { $currentBest = ($bestLine -replace '^SHA-256: ', '').Trim() }
    }
    if ($currentBest -ne $oldSha) {
        Write-Host "The new net passed against $Old, which is not the best net in BEST_NET.txt," -ForegroundColor Yellow
        Write-Host "so it was not offered as the new best. Play it against the best net to promote it." -ForegroundColor Yellow
    } else {
        $ans = Read-Host "The new net passed. Make it the best net for the next test? (Y/n)"
        if ($ans -notmatch '^[Nn]') {
            Set-Best $newCopy $newSha "Passed $tag at $TC on $(Get-Date -Format 'yyyy-MM-dd')"
            try { & (Join-Path $here "elo_history.ps1") -Kept -Id "$($tag)_$tcTag" -Note "promoted after this net-vs-net pack" }
            catch { Write-Host "The Elo history was not updated: $($_.Exception.Message)" -ForegroundColor Yellow }
        }
    }
}
