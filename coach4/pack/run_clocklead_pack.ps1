<#
Coach 4.0 clock-lead pack: Coach with ClockLeadExtension on against the same
Coach with it off, both with the same net, so the option is the only
difference. Build: this branch (coach4/clock-lead), features coach3-corrhist,
coach4-nnue and coach3-king-safety, x86-64-v3, no PGO.

The net: -Net if given, else the newest of trainer\overnight\BEST_NET.txt and
pack\BEST_NET.txt. Run from a separate worktree (such as G:\coach4-clocklead),
it also looks in the pack checkout (-Main G:\coach4, else the other worktree
with the newest BEST_NET.txt) for those files and for fastchess.exe and
8moves_v3.pgn, and puts the match folder in that checkout's pack\matches,
where its Elo history -Scan finds it.

Rules: fastchess, 8moves_v3 in random order, Hash 16, OpeningVariety off,
18 games at once, with an SPRT of elo0=0 elo1=10 (normalized Elo, 5% error
each way) that stops as soon as it decides: at most 4,000 games (2,000
opening pairs) at quick time controls such as 8+0.1 (Sir, Dec 19), 1,500
games at 60+0.6. Without a decision at the cap the result is UNDECIDED,
which is not a pass. It first plays 2 games to check the clock (the first go
must show the base plus one increment, wtime 8100 at 8+0.1, 60600 at
60+0.6) and stops if it is wrong; the line is saved in clock-check.txt in
the match folder. Any game Coach loses on time is flagged in SUMMARY.txt.

Run: RUN_CLOCKLEAD_PACK_8s.cmd (8+0.1, the usual one) or
RUN_CLOCKLEAD_PACK_60s.cmd (60+0.6). Unattended; run again to resume.
#>
param(
    [string]$TC = "8+0.1",
    [int]$Concurrency = 18,
    [int]$Pairs = 0,
    [string]$Sprt = "elo0=0 elo1=10 alpha=0.05 beta=0.05",
    [string]$Net = "",
    [string]$FastChess = "",
    [string]$Book = "",
    [string]$Main = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $here "..\..")).Path
$build = Join-Path $here "build"
New-Item -ItemType Directory -Force -Path $build | Out-Null

# Game cap (Sir, Dec 19): 4,000 games at quick time controls (base under
# 30 s), 1,500 at 60+0.6 and slower, unless -Pairs is given.
if ($Pairs -le 0) {
    $baseSeconds = 0.0
    $null = [double]::TryParse(($TC -split '\+')[0], [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$baseSeconds)
    $Pairs = if ($baseSeconds -gt 0 -and $baseSeconds -lt 30) { 2000 } else { 750 }
}

# The checkout where the packs run (nets, BEST_NET.txt, fastchess, the book,
# pack\matches), when this is a separate worktree: -Main, else the worktree
# of this repository whose BEST_NET.txt is newest. That is not always git's
# main checkout (G:\coach4 can itself be a worktree of another clone).
$mainRepo = ""
if ($Main) {
    if (-not (Test-Path (Join-Path $Main "coach4\pack") -PathType Container)) { throw "-Main $Main has no coach4\pack folder." }
    $mainRepo = (Resolve-Path $Main).Path
} else {
    $best = $null
    try {
        foreach ($line in (& git -C $repo worktree list --porcelain 2>$null)) {
            if ($line -notmatch '^worktree (.+)$') { continue }
            $w = $Matches[1].Trim() -replace '/', '\'
            if (-not (Test-Path $w -PathType Container)) { continue }
            $w = (Resolve-Path $w).Path
            if ($w.TrimEnd('\') -eq $repo.TrimEnd('\')) { continue }
            foreach ($f in @((Join-Path $w "coach4\pack\BEST_NET.txt"), (Join-Path $w "coach4\trainer\overnight\BEST_NET.txt"))) {
                if (Test-Path $f -PathType Leaf) {
                    $t = (Get-Item $f).LastWriteTime
                    if (-not $best -or $t -gt $best.Time) { $best = [pscustomobject]@{ Path = $w; Time = $t } }
                }
            }
        }
    } catch { $best = $null }
    if ($best) { $mainRepo = $best.Path }
}
$packDirs = @($here)
if ($mainRepo) {
    $packDirs += (Join-Path $mainRepo "coach4\pack")
    $packDirs += (Join-Path $mainRepo "coach4")
    Write-Host "Pack checkout: $mainRepo (nets, fastchess, the book and the match folder are there)" -ForegroundColor Cyan
}
function Find-InPacks([string]$name) {
    foreach ($d in $packDirs) {
        foreach ($sub in @("", "fastchess", "books", "tools")) {
            $p = if ($sub) { Join-Path (Join-Path $d $sub) $name } else { Join-Path $d $name }
            if (Test-Path $p -PathType Leaf) { return (Resolve-Path $p).Path }
        }
    }
    return ""
}
if (-not $FastChess) { $FastChess = Find-InPacks "fastchess.exe" }
if (-not $Book) { $Book = Find-InPacks "8moves_v3.pgn" }
$outRoot = if ($mainRepo) { Join-Path $mainRepo "coach4\pack\matches" } else { "" }

if (-not $Net) {
    $choices = @()
    $bestFiles = @((Join-Path $repo "coach4\trainer\overnight\BEST_NET.txt"), (Join-Path $here "BEST_NET.txt"))
    if ($mainRepo) { $bestFiles += @((Join-Path $mainRepo "coach4\trainer\overnight\BEST_NET.txt"), (Join-Path $mainRepo "coach4\pack\BEST_NET.txt")) }
    foreach ($f in $bestFiles) {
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
    -FastChess $FastChess -Book $Book -OutRoot $outRoot -Unattended -ClockCheck
