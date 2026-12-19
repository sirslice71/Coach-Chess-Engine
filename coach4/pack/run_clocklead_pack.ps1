<#
Coach 4.0 clock-lead pack: Coach with ClockLeadExtension on against the same
Coach with it off, both with the same net, so the option is the only
difference. Build: this branch (coach4/clock-lead), features coach3-corrhist,
coach4-nnue and coach3-king-safety, x86-64-v3, no PGO.

The net: -Net if given, else the newest of trainer\overnight\BEST_NET.txt and
pack\BEST_NET.txt.

Rules: fastchess, 8moves_v3 in random order, Hash 16, OpeningVariety off,
18 games at once, at most 750 opening pairs (1,500 games, the rule for every
pack), with an SPRT of elo0=0 elo1=10 (normalized Elo, 5% error each way)
that stops as soon as it decides. Without a decision at the cap the result
is UNDECIDED, which is not a pass. It first plays 2 games to check the clock
(the first go must show wtime 10100 at 10+0.1, 60600 at 60+0.6) and stops if
it is wrong; the line is saved in clock-check.txt in the match folder.

Run: RUN_CLOCKLEAD_PACK_10s.cmd (10+0.1) or RUN_CLOCKLEAD_PACK_60s.cmd
(60+0.6). Unattended; run again to resume a stopped match.
#>
param(
    [string]$TC = "10+0.1",
    [int]$Concurrency = 18,
    [int]$Pairs = 750,
    [string]$Sprt = "elo0=0 elo1=10 alpha=0.05 beta=0.05",
    [string]$Net = "",
    [string]$FastChess = "",
    [string]$Book = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $here "..\..")).Path
$build = Join-Path $here "build"
New-Item -ItemType Directory -Force -Path $build | Out-Null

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
Write-Host "Net: $Net (SHA-256 $netSha)" -ForegroundColor Cyan

$exe = Join-Path $here "coach4-clocklead.exe"
if (-not $SkipBuild -or -not (Test-Path $exe)) {
    Write-Host "Building Coach with net support and the clock-lead option ..." -ForegroundColor Cyan
    $savedFlags = $env:RUSTFLAGS
    $env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
    Push-Location (Join-Path $repo "coach3")
    try {
        & cargo build --release --locked --bin coach2-uci --features "coach3-corrhist,coach4-nnue,coach3-king-safety" --target-dir (Join-Path $build "target-clocklead")
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    } finally {
        Pop-Location
        $env:RUSTFLAGS = $savedFlags
    }
    Copy-Item -Force (Join-Path $build "target-clocklead\release\coach2-uci.exe") $exe
}

# The engine must offer the option and load the net before any game.
$probe = "uci`nsetoption name EvalFile value $Net`nisready`nquit`n" | & $exe 2>&1 | Out-String
if ($probe -notmatch "option name ClockLeadExtension") { Write-Host $probe; throw "This engine has no ClockLeadExtension option. Run this from the coach4/clock-lead branch." }
if ($probe -notmatch "EvalFile .* loaded") { Write-Host $probe; throw "Coach did not load $Net" }

$netTag = $netSha.Substring(0, 8)
& (Join-Path $here "run_pack.ps1") -TC $TC `
    -CandidateExe "coach4-clocklead.exe" -CandidateName "clocklead-on" -CandidateOption "EvalFile=$Net;ClockLeadExtension=true" `
    -BaselineExe "coach4-clocklead.exe" -BaselineName "clocklead-off" -BaselineOption "EvalFile=$Net;ClockLeadExtension=false" `
    -Tag "clocklead_$netTag" -Concurrency $Concurrency -Pairs $Pairs -Sprt $Sprt `
    -FastChess $FastChess -Book $Book -Unattended -ClockCheck
