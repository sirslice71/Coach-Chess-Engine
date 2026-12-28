<#
Coach 4.0 net-against-net pack: a new net against the current best net, both
played by the same Coach engine from this branch (feature coach4-nnue,
x86-64-v3, no PGO), so the net is the only difference.

The current best net is kept in nets\ next to this script and named in
BEST_NET.txt. The first time, the script asks which net is the best (the
first net, for example checkpoints\coach4-768x256-40\quantised.bin) and keeps
a copy. When the new net passes, it offers to make it the new best.

Rules: fastchess, 8moves_v3 in random order, Hash 16, OpeningVariety off,
18 games at once, with an SPRT of elo0=0 elo1=10 (normalized Elo, 5% error
each way) that stops as soon as it decides. At most 2,000 opening pairs
(4,000 games) at fast time controls such as 8+0.1, 750 pairs (1,500 games)
at 60+0.6 and slower; -Pairs sets it by hand. Without a decision at the cap the result is UNDECIDED, which is not
a pass, except as a soft pass: undecided at the cap with LLR 1 or more
(Sir's rule, Dec 21) counts as kept, logged as "kept (soft pass)". With -NoSprt, the 3.x rule applies: over 50% pass, 48 to 50% near
miss, under 48% reject.

Run: drag the new net's quantised.bin onto RUN_NET_VS_BEST_8s.cmd (8+0.1),
RUN_NET_VS_BEST_10s.cmd (10+0.1)
or RUN_NET_VS_BEST_60s.cmd (60+0.6), or from PowerShell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\run_net_vs_net.ps1 -New C:\path\quantised.bin -TC 10+0.1
Options: -Old <net>  -Concurrency 18  -Pairs 2000  -Sprt "elo0=0 elo1=10 alpha=0.05 beta=0.05"
         -NoSprt  -FastChess <path>  -Book <path>  -SkipCheck  -SkipBuild
         -AutoPromote  (a net that passes, or soft-passes, becomes the best net
                        with no question; Sir's rule for the automated loop, Dec 21.
                        Also asks nothing before the match: the clock check is
                        played and the match starts by itself if it is right)
         -SoftPassLlr 1  (LLR needed at the cap for a soft pass)
         -Measure -Old <net>  (release check: play every game with no SPRT,
                        ask nothing, never touch BEST_NET.txt, and print the
                        gap against -ReleaseBar, 30 Elo by default; Sir's
                        release rule, Dec 22: a 4.0.x release needs the best
                        net to beat the last release's net by 30 Elo)
#>
param(
    [string]$SharedPack = "",
    [string]$LoopTag = "",
    [string]$New = "",
    [string]$Old = "",
    [string]$TC = "8+0.1",
    [int]$Concurrency = 18,
    [int]$Pairs = 0,
    [string]$Sprt = "elo0=0 elo1=10 alpha=0.05 beta=0.05",
    [switch]$NoSprt,
    [string]$FastChess = "",
    [string]$Book = "",
    [switch]$SkipCheck,
    [switch]$SkipBuild,
    [switch]$AutoPromote,
    [switch]$ScreenOnly,
    [string]$DecisionFile = "",
    [int]$Srand = 0,
    [double]$SoftPassLlr = 1.0,
    [switch]$Measure,
    [double]$ReleaseBar = 30
)

$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
if ($ScreenOnly -and (!$LoopTag -or !$Old -or !$New -or $Measure -or $AutoPromote)) {
    throw 'ScreenOnly requires a loop match with both nets and cannot promote'
}
if ($DecisionFile -and (!$LoopTag -or !$AutoPromote -or $NoSprt)) { throw 'Invalid loop decision mode' }
if ($LoopTag -and $AutoPromote -and !$DecisionFile) { throw 'Loop promotion requires a saved decision' }
if ($Measure) {
    if (-not $Old) { throw "-Measure needs -Old: the net to measure against (for example the release net)." }
    if ($AutoPromote) { throw "-Measure never promotes; leave out -AutoPromote." }
    $NoSprt = $true
}
# Game cap (Sir, Dec 19): 4,000 games at fast time controls (base under 30 s,
# such as 8+0.1), 1,500 at 60+0.6 and slower, unless -Pairs is given.
if ($Pairs -le 0) {
    $baseSeconds = 0.0
    $null = [double]::TryParse(($TC -split '\+')[0], [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$baseSeconds)
    $Pairs = if ($baseSeconds -gt 0 -and $baseSeconds -lt 30) { 2000 } else { 750 }
}
$repo = (Resolve-Path (Join-Path $here "..\..")).Path
$build = Join-Path $here "build"
if (-not $SharedPack) { $SharedPack = $here }
$nets = Join-Path $SharedPack "nets"
$bestFile = Join-Path $SharedPack "BEST_NET.txt"
if ($LoopTag -and (-not (Test-Path $bestFile) -or -not $Old -or -not $New)) { throw 'Missing loop net inputs' }
New-Item -ItemType Directory -Force -Path $build, $nets | Out-Null

function Ask-Net([string]$given, [string]$question) {
    $path = $given
    while (-not $path -or -not (Test-Path $path -PathType Leaf)) {
        if ($LoopTag) { throw "Missing net $path" }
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
    if ((Get-Sha $copy) -ne $sha) { throw "Damaged net copy: $copy" }
    return $copy
}

function Set-Best([string]$path, [string]$sha, [string]$note) {
    Set-Content -Path "$bestFile.tmp" -Value @($path, "SHA-256: $sha", $note)
    if (Test-Path $bestFile) { [IO.File]::Replace("$bestFile.tmp",$bestFile,"$bestFile.bak") }
    else { [IO.File]::Move("$bestFile.tmp",$bestFile) }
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
if (-not $Measure -and -not $ScreenOnly -and ($firstBest -or -not (Test-Path $bestFile))) { Set-Best $oldCopy $oldSha "First best: $Old" }
$newTag = $newSha.Substring(0, 8)
$oldTag = $oldSha.Substring(0, 8)
Write-Host "New:  $New (SHA-256 $newSha)" -ForegroundColor Cyan
Write-Host "Best: $Old (SHA-256 $oldSha)" -ForegroundColor Cyan

$exe = Join-Path $here "coach4-nnue.exe"
if (!$DecisionFile) {
    if ($SkipBuild -and $LoopTag -and !(Test-Path $exe)) { throw "Missing original match engine" }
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
        $probe = & (Join-Path $PSScriptRoot 'uci_probe.ps1') -Engine $exe -Mode coach -Net $Net
        if ($probe -notmatch "EvalFile .* loaded") {
            Write-Host $probe
            throw "Coach did not load $net"
        }
        ($probe -split "`n" | Where-Object { $_ -match "EvalFile" }) | ForEach-Object { Write-Host $_.Trim() -ForegroundColor Green }
    }
}

$tag = "net_$($newTag)_vs_$($oldTag)"
if ($LoopTag) { $tag = $LoopTag }
$sprtArg = if ($NoSprt) { "" } else { $Sprt }
# -AutoPromote is for runs nobody watches (the overnight loop), so the pack
# asks nothing: it still plays the 2-game clock check, but starts the match by
# itself when the check is right and stops with an error when it is not, and
# it resumes a stopped run with the same settings.
$unattendedArgs = @{}
if ($AutoPromote -or $Measure -or $ScreenOnly) { $unattendedArgs = @{ Unattended = $true; ClockCheck = (-not $SkipCheck) } }
$summary = Join-Path $here "matches\$($tag)_8p01\SUMMARY.txt"
$finished = $LoopTag -and (Test-Path $summary) -and (Select-String -Path $summary -Pattern '^(PASS|REJECT|NEAR MISS|UNDECIDED):')
if ($DecisionFile -and !$finished) { throw "Missing completed first match" }
if (-not $finished) {
& (Join-Path $here "run_pack.ps1") -TC $TC `
    -CandidateExe "coach4-nnue.exe" -CandidateName "new-$newTag" -CandidateOption "EvalFile=$newCopy" `
    -BaselineExe "coach4-nnue.exe" -BaselineName "best-$oldTag" -BaselineOption "EvalFile=$oldCopy" `
    -Srand $Srand -Tag $tag -Concurrency $Concurrency -Pairs $Pairs -Sprt $sprtArg `
    -FastChess $FastChess -Book $Book -SkipCheck:$SkipCheck @unattendedArgs
}

$tcTag = $TC.Replace("+", "p").Replace(".", "")
$summary = Join-Path $here "matches\$($tag)_$tcTag\SUMMARY.txt"
# Soft pass (Sir, Dec 21): the SPRT reached the game cap undecided with an
# LLR of at least $SoftPassLlr. Only at the cap: run_pack writes UNDECIDED
# only once every game is played.
$lines = if (Test-Path $summary) { @(Get-Content $summary) } else { @() }
if ($LoopTag) {
    if ($lines.Count -lt 4 -or -not $lines[0].StartsWith("Coach pack: new-$newTag (EvalFile=$newCopy) vs best-$oldTag (EvalFile=$oldCopy) at 8+0.1") -or
        $lines[1] -notmatch '^Games: (\d+),' ) { throw "Invalid match summary $summary" }
    $played = [int]$Matches[1]
    if ($played -lt 1 -or ($NoSprt -and $played -ne 4000) -or
        (-not $NoSprt -and $lines[3] -notmatch '^(PASS: SPRT accepted H1|REJECT: SPRT accepted H0|UNDECIDED:)' ) -or
        ($lines[3] -match '^UNDECIDED:' -and $played -lt 4000)) { throw "Unfinished match $summary" }
    & (Join-Path $here 'elo_history.ps1') -FromMatch (Split-Path $summary) -HistoryDir (Join-Path $SharedPack 'history') -Quiet
}
if ($ScreenOnly) { return }
$passed = if ($LoopTag) { $lines[3] -match '^PASS: SPRT accepted H1' } else { [bool]($lines -match "^PASS") }
$softPass = $false
$softLlr = ""
$undecided = $lines | Where-Object { $_ -match '^UNDECIDED:.*\(LLR (-?[\d.]+) of' } | Select-Object -First 1
if ($LoopTag -and $lines[3] -notmatch '^UNDECIDED:') { $undecided = $null }
if (!$LoopTag -and -not $passed -and -not $NoSprt -and $undecided) {
    $null = $undecided -match '\(LLR (-?[\d.]+) of'
    $softLlr = $Matches[1]
    $softPass = [double]::Parse($softLlr, [Globalization.CultureInfo]::InvariantCulture) -ge $SoftPassLlr
}
$eloLine = ($lines | Where-Object { $_ -match '^\s*Elo:' } | Select-Object -First 1)
$eloText = if ($eloLine) { ($eloLine -replace '^\s*Elo:\s*', '').Trim() } else { "" }
if ($softPass) {
    Write-Host "Undecided at the cap with LLR $softLlr (at least $SoftPassLlr): a soft pass." -ForegroundColor Green
}
if ($DecisionFile) {
    $state = Get-Content -LiteralPath $DecisionFile -Raw -Encoding UTF8 | ConvertFrom-Json
    $first = $state.lastResults.match
    if ($state.stage -ne 'match' -or $state.decision -ne 'promote' -or
        $state.candidateSha -ne $newSha -or $state.bestSha -ne $oldSha -or
        $first.folder -ne (Split-Path $summary) -or $first.summarySha -ne (Get-Sha $summary)) {
        throw 'Loop decision does not match completed pack'
    }
    if (!$passed) {
        $combined = $state.lastResults.combined
        if ($lines[3] -notmatch '^UNDECIDED:') { throw 'First match rejected' }
        if ($played -ne 4000 -or $first.llr -lt 1 -or $combined.games -ne 8000 -or $combined.llr -lt 1 -or
            $state.lastResults.confirm.srand -eq $first.srand) { throw 'Missing combined pass' }
        $softPass = $true
        $softLlr = $combined.llr
        $eloText = "$($combined.elo) +/- $($combined.error) combined"
    }
}
if ($Measure) {
    # Release check: report the gap; BEST_NET.txt and the history's kept rows stay as they are.
    $m = [regex]::Match($eloText, '^(-?[\d.]+)\s*\+/-\s*([\d.]+)')
    if ($m.Success) {
        $inv = [Globalization.CultureInfo]::InvariantCulture
        $gap = [double]::Parse($m.Groups[1].Value, $inv)
        $err = [double]::Parse($m.Groups[2].Value, $inv)
        $low = $gap - $err
        $high = $gap + $err
        Write-Host ("Gap against {0}: {1:0.0} +/- {2:0.0} Elo (95% range {3:0.0} to {4:0.0}); release bar {5:0} Elo." -f $oldTag, $gap, $err, $low, $high, $ReleaseBar) -ForegroundColor Cyan
        # Sir's rule (Dec 23): the measured figure decides; 30 or more releases.
        if ($gap -ge $ReleaseBar) { Write-Host ("{0:0.0} Elo is at or above the {1:0} Elo bar: a 4.0.x release is due (coach4\release\make_release.py --check-summary)." -f $gap, $ReleaseBar) -ForegroundColor Green }
        else { Write-Host ("{0:0.0} Elo is below the {1:0} Elo bar: no release yet." -f $gap, $ReleaseBar) -ForegroundColor Yellow }
    } else {
        Write-Host "No Elo figure in $summary, so the gap could not be read." -ForegroundColor Red
    }
    Write-Host "Release check only: BEST_NET.txt was not changed." -ForegroundColor Cyan
} elseif ($passed -or $softPass) {
    $currentBest = $oldSha
    if (Test-Path $bestFile) {
        $bestLine = Get-Content $bestFile | Where-Object { $_ -match '^SHA-256: ([0-9a-f]{64})' } | Select-Object -First 1
        if ($bestLine) { $currentBest = ($bestLine -replace '^SHA-256: ', '').Trim() }
    }
    if ($LoopTag) {
        $active = (Get-Content -LiteralPath $bestFile -TotalCount 1).Trim().Trim('"')
        if (-not [IO.Path]::IsPathRooted($active)) { $active = Join-Path $SharedPack $active }
        $currentBest = Get-Sha $active
        if ($currentBest -ne $oldSha -and $currentBest -ne $newSha) { throw 'Best changed during match' }
    }
    if ($LoopTag -and $currentBest -eq $newSha) {
        & (Join-Path $here "elo_history.ps1") -HistoryDir (Join-Path $SharedPack "history") -Kept -SoftPass:$softPass -Id "$($tag)_$tcTag" -Quiet
        return
    }
    if ($currentBest -ne $oldSha) {
        Write-Host "The new net passed against $Old, which is not the best net in BEST_NET.txt," -ForegroundColor Yellow
        Write-Host "so it was not offered as the new best. Play it against the best net to promote it." -ForegroundColor Yellow
    } else {
        $how = if ($softPass) { "soft-passed (LLR $softLlr at the cap)" } else { "passed" }
        if ($AutoPromote) {
            Write-Host "The new net $how; -AutoPromote makes it the best net." -ForegroundColor Green
            $ans = "Y"
        } else {
            $ans = Read-Host "The new net $how. Make it the best net for the next test? (Y/n)"
        }
        if ($ans -notmatch '^[Nn]') {
            $bestNote = if ($softPass) { "Soft pass $tag at $TC on $(Get-Date -Format 'yyyy-MM-dd'): LLR $softLlr at the cap, Elo $eloText" } else { "Passed $tag at $TC on $(Get-Date -Format 'yyyy-MM-dd')" }
            Set-Best $newCopy $newSha $bestNote
            $histNote = if ($softPass) { "soft pass: undecided at the cap, LLR $softLlr, Elo $eloText; promoted after this net-vs-net pack" } else { "promoted after this net-vs-net pack" }
            try { & (Join-Path $here "elo_history.ps1") -HistoryDir (Join-Path $SharedPack "history") -Kept -SoftPass:$softPass -Id "$($tag)_$tcTag" -Note $histNote }
            catch { if ($LoopTag) { throw }; Write-Host "The Elo history was not updated: $($_.Exception.Message)" -ForegroundColor Yellow }
        }
    }
}
