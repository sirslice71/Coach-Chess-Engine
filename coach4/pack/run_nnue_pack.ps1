<#
Coach 4.0 NNUE pack: Coach with a net (EvalFile) against a released Coach:
v3.0.0 by default, or v3.1.0 with -BaseTag v3.1.0 (RUN_NNUE_VS_310_*.cmd).

Builds both engines on this PC the same way (cargo release, x86-64-v3, pawn
correction history, no PGO) so the only difference is the net: the
candidate from this branch (feature coach4-nnue), the baseline from its tag
(a git worktree in build\v300-src or build\v310-src; 3.1.0 with king
safety on, as released). Then plays the standard pack with run_pack.ps1: fastchess, 750 opening pairs (1,500 games), 8moves_v3 in
random order, Hash 16, OpeningVariety off, 18 games at once.

Run: drag the net's quantised.bin onto RUN_NNUE_PACK_10s.cmd (10+0.1) or
RUN_NNUE_PACK_60s.cmd (60+0.6), or from PowerShell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\run_nnue_pack.ps1 -Net C:\path\quantised.bin -TC 10+0.1
Options: -Concurrency 18  -Pairs 750  -FastChess <path>  -Book <path>  -SkipCheck  -SkipBuild

Pass: over 50%. Near miss: 48 to 50% (retest at 60+0.6). Reject: under 48%.
#>
param(
    [string]$Net = "",
    [string]$TC = "10+0.1",
    [int]$Concurrency = 18,
    [int]$Pairs = 750,
    [string]$FastChess = "",
    [string]$Book = "",
    [switch]$SkipCheck,
    [switch]$SkipBuild,
    [ValidateSet("v3.0.0", "v3.1.0")]
    [string]$BaseTag = "v3.0.0"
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
$baseShort = $BaseTag.Replace(".", "").TrimStart("v")
$base = Join-Path $here "coach3-v$baseShort.exe"
# Each release's own playing features (3.1.0 added king safety).
$baseFeatures = if ($BaseTag -eq "v3.1.0") { "coach3-corrhist,coach3-king-safety" } else { "coach3-corrhist" }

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

    $baseSrc = Join-Path $build "v$baseShort-src"
    if (-not (Test-Path (Join-Path $baseSrc "coach3\Cargo.toml"))) {
        Write-Host "Checking out tag $BaseTag into $baseSrc ..." -ForegroundColor Cyan
        & git -C $repo fetch --tags --quiet
        & git -C $repo worktree add --detach $baseSrc $BaseTag
        if ($LASTEXITCODE -ne 0) { throw "could not check out $BaseTag" }
    }
    Write-Host "Building Coach $BaseTag the same way ..." -ForegroundColor Cyan
    Build-Engine (Join-Path $baseSrc "coach3") $baseFeatures (Join-Path $build "target-v$baseShort") $base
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
    -BaselineExe "coach3-v$baseShort.exe" -BaselineName "coach3-$BaseTag" -BaselineOption "" `
    -Tag "nnue_vs_v$($baseShort)_$($hash.Substring(0, 8))" -Concurrency $Concurrency -Pairs $Pairs `
    -FastChess $FastChess -Book $Book -SkipCheck:$SkipCheck
Write-Host "($label)"
