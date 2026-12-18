<#
Coach 4.0 NNUE pack: Coach with a net (EvalFile) against Coach v3.0.0.

Builds both engines on this PC the same way (cargo release, x86-64-v3, pawn
correction history, no PGO) so the only difference is the net: the
candidate from this branch (feature coach4-nnue), the baseline from tag
v3.0.0 (a git worktree in build\v300-src). Then plays the standard pack with
run_pack.ps1: fastchess, 750 opening pairs (1,500 games), 8moves_v3 in
random order, Hash 16, OpeningVariety off, 4 games at once.

Run: drag the net's quantised.bin onto RUN_NNUE_PACK_10s.cmd (10+0.1) or
RUN_NNUE_PACK_60s.cmd (60+0.6), or from PowerShell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\run_nnue_pack.ps1 -Net C:\path\quantised.bin -TC 10+0.1
Options: -Concurrency 4  -Pairs 750  -FastChess <path>  -Book <path>  -SkipCheck  -SkipBuild

Pass: over 50%. Near miss: 48 to 50% (retest at 60+0.6). Reject: under 48%.
#>
param(
    [string]$Net = "",
    [string]$TC = "10+0.1",
    [int]$Concurrency = 4,
    [int]$Pairs = 750,
    [string]$FastChess = "",
    [string]$Book = "",
    [switch]$SkipCheck,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $here "..\..")).Path
$build = Join-Path $here "build"
New-Item -ItemType Directory -Force -Path $build | Out-Null

while (-not $Net -or -not (Test-Path $Net -PathType Leaf)) {
    if ($Net) { Write-Host "Not found: $Net" -ForegroundColor Red }
    $Net = (Read-Host "Where is the net (quantised.bin)? Paste its full path").Trim().Trim('"')
}
$Net = (Resolve-Path $Net).Path
$hash = (Get-FileHash -Algorithm SHA256 $Net).Hash.ToLower()
Write-Host "Net: $Net" -ForegroundColor Cyan
Write-Host "SHA-256: $hash"

$cand = Join-Path $here "coach4-nnue.exe"
$base = Join-Path $here "coach3-v300.exe"

function Build-Engine([string]$crate, [string]$features, [string]$targetDir, [string]$copyTo) {
    $old = $env:RUSTFLAGS
    $env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
    Push-Location $crate
    try {
        & cargo build --release --locked --bin coach2-uci --features $features --target-dir $targetDir
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed in $crate" }
    } finally {
        Pop-Location
        $env:RUSTFLAGS = $old
    }
    Copy-Item -Force (Join-Path $targetDir "release\coach2-uci.exe") $copyTo
}

if (-not $SkipBuild -or -not (Test-Path $cand) -or -not (Test-Path $base)) {
    Write-Host "Building the NNUE engine from this branch ..." -ForegroundColor Cyan
    Build-Engine (Join-Path $repo "coach3") "coach3-corrhist,coach4-nnue" (Join-Path $build "target-nnue") $cand

    $v300 = Join-Path $build "v300-src"
    if (-not (Test-Path (Join-Path $v300 "coach3\Cargo.toml"))) {
        Write-Host "Checking out tag v3.0.0 into $v300 ..." -ForegroundColor Cyan
        & git -C $repo fetch --tags --quiet
        & git -C $repo worktree add --detach $v300 v3.0.0
        if ($LASTEXITCODE -ne 0) { throw "could not check out v3.0.0" }
    }
    Write-Host "Building Coach v3.0.0 the same way ..." -ForegroundColor Cyan
    Build-Engine (Join-Path $v300 "coach3") "coach3-corrhist" (Join-Path $build "target-v300") $base
}

# The candidate must load the net before any game is played.
$probe = "uci`nsetoption name EvalFile value $Net`nisready`nquit`n" | & $cand 2>&1 | Out-String
if ($probe -notmatch "EvalFile .* loaded") {
    Write-Host $probe
    throw "The NNUE engine did not load $Net"
}
($probe -split "`n" | Where-Object { $_ -match "EvalFile" }) | ForEach-Object { Write-Host $_.Trim() -ForegroundColor Green }

$label = "net " + $hash.Substring(0, 12)
Set-Content -Path (Join-Path $here "LAST_NET.txt") -Value @("Net: $Net", "SHA-256: $hash", "TC: $TC")

& (Join-Path $here "run_pack.ps1") -TC $TC `
    -CandidateExe "coach4-nnue.exe" -CandidateName "coach4-nnue" -CandidateOption "EvalFile=$Net" `
    -BaselineExe "coach3-v300.exe" -BaselineName "coach3-v3.0.0" -BaselineOption "" `
    -Tag "nnue_vs_v300_$($hash.Substring(0, 8))" -Concurrency $Concurrency -Pairs $Pairs `
    -FastChess $FastChess -Book $Book -SkipCheck:$SkipCheck
Write-Host "($label)"
