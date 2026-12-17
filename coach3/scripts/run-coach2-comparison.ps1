param(
    [Parameter(Mandatory=$true)][string]$Coach3,
    [Parameter(Mandatory=$true)][string]$Coach2Root,
    [ValidateRange(0.001,3600)][decimal]$BaseSeconds = 8,
    [ValidateRange(0,60)][decimal]$IncrementSeconds = 0.08,
    [ValidateRange(2,1000)][int]$Games = 48,
    [ValidateRange(0,1000)][int]$OpeningOffset = 0
)
# Preregistered paired comparison: released Coach2 v2.0.0 (frozen efc9907, Node) versus the
# opt-in Rust coach2-uci port. Settings are fixed in COACH2-COMPARISON-PLAN.md; do not tune them
# per run and never rerun with another seed or opening order to get a better score.
$ErrorActionPreference = 'Stop'
if ($Games % 2 -ne 0) { throw 'Games must be even for paired colors.' }
if ($BaseSeconds * 1000 -ne [decimal]::Floor($BaseSeconds * 1000) -or $IncrementSeconds * 1000 -ne [decimal]::Floor($IncrementSeconds * 1000)) { throw 'Clock precision must be whole milliseconds.' }
$culture = [Globalization.CultureInfo]::InvariantCulture
$baseText = $BaseSeconds.ToString('0.###', $culture)
$incrementText = $IncrementSeconds.ToString('0.###', $culture)
if ($env:GITHUB_ACTIONS -cne 'true') { throw 'This bounded comparison runner is GitHub Actions only.' }
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    $pairs = $Games / 2; $maxMoves = 150; $seed = 20261217
    $timeControl = "$baseText+$incrementText"; $timeMarginMs = 0; $hashMb = 256
    $coach2Commit = 'efc9907e55ab2f4550b71d1cc767c6eb3c0932dd'
    $Coach2Root = (Resolve-Path -LiteralPath $Coach2Root).Path
    $Coach3 = (Resolve-Path -LiteralPath $Coach3).Path
    $head = (& git -C $Coach2Root rev-parse HEAD).Trim()
    if ($head -cne $coach2Commit) { throw "Coach2 reference is $head, expected $coach2Commit" }
    & git -C $Coach2Root diff --quiet HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Coach2 reference checkout is not clean.' }
    $coach2Script = Join-Path $Coach2Root 'uci.js'
    $node = (Get-Command node -CommandType Application | Select-Object -First 1).Source
    $output = Join-Path $root 'artifacts\coach2-comparison'
    if (Test-Path -LiteralPath $output) { throw 'Refusing to reuse the comparison directory.' }
    New-Item -ItemType Directory -Path $output | Out-Null
    $epd = Join-Path $output 'openings.epd'
    python scripts/prepare_coach2_comparison.py --openings reference-inputs/coach2-comparison-openings.tsv --fixtures src/fixtures.rs --epd $epd --pairs $pairs --offset $OpeningOffset --additional-openings reference-inputs/coach2-long-match-additional.tsv
    if ($LASTEXITCODE -ne 0) { throw 'Held-out opening validation failed.' }

    $tools = Join-Path $root 'artifacts\cloud-tools'
    if (Test-Path -LiteralPath $tools) { throw 'Refusing to reuse tool staging directory.' }
    New-Item -ItemType Directory -Path $tools | Out-Null
    $archive = Join-Path $tools 'cutechess-1.5.1-win64.zip'
    $url = 'https://github.com/cutechess/cutechess/releases/download/v1.5.1/cutechess-1.5.1-win64.zip'
    $expectedHash = '048942ca3473db860cb914fe94108da37051f693f47e368688ec6ec450f924bc'
    Invoke-WebRequest -Uri $url -OutFile $archive
    if ((Get-Item -LiteralPath $archive).Length -ne 37987786 -or
        (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ine $expectedHash) {
        throw 'CuteChess release archive size/hash mismatch; refusing extraction/execution.'
    }
    Expand-Archive -LiteralPath $archive -DestinationPath (Join-Path $tools 'cutechess')
    $managers = @(Get-ChildItem -LiteralPath (Join-Path $tools 'cutechess') -Filter 'cutechess-cli.exe' -File -Recurse)
    if ($managers.Count -ne 1) { throw 'Expected exactly one pinned CuteChess CLI.' }

    $pgn = Join-Path $output 'match.pgn'
    $arguments = @(
        '-debug','all',
        '-engine','name=Coach2',"cmd=$node","arg=$coach2Script","dir=$Coach2Root",'proto=uci','option.OpeningVariety=false',
        '-engine','name=Coach3',"cmd=$Coach3",'proto=uci',
        '-each',"tc=$timeControl","timemargin=$timeMarginMs","option.Hash=$hashMb",
        '-games','2','-rounds',"$pairs",'-repeat','2',
        '-concurrency','1','-srand',"$seed",'-maxmoves',"$maxMoves",
        '-openings',"file=$epd",'format=epd','order=sequential',
        '-pgnout',"$pgn"
    )
    [ordered]@{
        sourceCommit = $env:GITHUB_SHA
        coach3SourceCommit = $env:COACH3_SOURCE_COMMIT
        openingOffset = $OpeningOffset
        baseMs = [long]($BaseSeconds * 1000); incrementMs = [long]($IncrementSeconds * 1000)
        coach2Commit = $coach2Commit
        coach2UciJsSha256 = (Get-FileHash -LiteralPath $coach2Script -Algorithm SHA256).Hash
        nodeVersion = (& $node --version).Trim()
        coach3Sha256 = (Get-FileHash -LiteralPath $Coach3 -Algorithm SHA256).Hash
        pairs = $pairs; games = 2 * $pairs; seed = $seed; maxMovesAdjudication = $maxMoves
        timeControl = $timeControl; timeMarginMs = $timeMarginMs; hashMb = $hashMb
        concurrency = 1; ponder = $false; openingVariety = $false
        openingsSha256 = (Get-FileHash -LiteralPath $epd -Algorithm SHA256).Hash
        managerVersion = '1.5.1'; managerArchiveSha256 = $expectedHash
        managerExecutableSha256 = (Get-FileHash -LiteralPath $managers[0].FullName -Algorithm SHA256).Hash
        rulesLibrary = 'chess==1.11.2'
        toolLicensing = 'External GPL test tool only; no implementation copied into the MIT engine and no tool binaries uploaded.'
        arguments = $arguments
    } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $output 'config.json') -Encoding UTF8

    $transcript = [IO.StreamWriter]::new((Join-Path $output 'protocol.jsonl'), $false)
    try {
        & $managers[0].FullName @arguments 2>&1 | ForEach-Object {
            $line = $_.ToString()
            [ordered]@{ line = $line } | ConvertTo-Json -Compress | ForEach-Object { $transcript.WriteLine($_) }
            if ($line -notmatch '^\d+\s+[<>]') { $line }
        }
        $exitCode = $LASTEXITCODE
    }
    finally { $transcript.Dispose() }
    if ($exitCode -ne 0) { throw "CuteChess failed ($exitCode)." }
    python scripts/validate_coach2_comparison.py $output --max-moves $maxMoves --base-seconds $baseText --increment-seconds $incrementText --games $Games
    if ($LASTEXITCODE -ne 0) { throw 'Independent match/clock/protocol validation failed; no result reported.' }
}
finally { Pop-Location }
