param(
    [string]$Reference,
    [string]$Candidate,
    [string]$Lab,
    [string]$CuteChess,
    [ValidateRange(1,1000)][int]$Pairs = 10,
    [ValidateRange(0.05,60)][double]$SecondsPerMove = 1,
    [ValidateRange(0,1000)][int]$MaxMoves = 0,
    [ValidateRange(1,2147483647)][int]$Seed = 20261214,
    [string]$OutputDirectory,
    [switch]$Run,
    [switch]$IdleConfirmed,
    [switch]$DebugProtocol,
    [switch]$AllowIdentical,
    [ValidateSet('legacy','smoke16')][string]$OpeningPolicy = 'legacy',
    [ValidateRange(0,1000)][int]$TimeMarginMs = 100,
    [switch]$Cloud,
    [switch]$QuietProtocol
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if ($Cloud -and $env:GITHUB_ACTIONS -cne 'true') { throw 'Cloud matches require GitHub Actions.' }
if ($Cloud -and $IdleConfirmed) { throw 'Cloud runs cannot assert IdleConfirmed.' }
if ($Cloud -and ($OpeningPolicy -ne 'smoke16' -or -not $DebugProtocol -or $MaxMoves -le 0 -or $AllowIdentical)) { throw 'Cloud smoke requires distinct binaries, smoke16, DebugProtocol and a finite move cap.' }
if ($Run -and -not ($IdleConfirmed -or $Cloud)) { throw 'Timed matches require -Run -IdleConfirmed. Keep dry-run mode while other matches are running.' }
if ([double]::IsNaN($SecondsPerMove) -or [double]::IsInfinity($SecondsPerMove)) { throw 'SecondsPerMove must be finite.' }
if (-not $Reference) { $Reference = Join-Path $root 'artifacts\binaries\coach-bootstrap.exe' }
if (-not $Candidate) { $Candidate = Join-Path $root 'artifacts\binaries\coach-ordering-candidate.exe' }
if (-not $Lab) { $Lab = Join-Path $root 'artifacts\binaries\coach-lab.exe' }
if (-not $CuteChess) { $CuteChess = Join-Path $env:LOCALAPPDATA 'Programs\Cute Chess\cutechess-cli.exe' }
foreach ($file in @($Reference,$Candidate,$Lab,$CuteChess)) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Required executable not found: $file" }
}
$Reference = (Resolve-Path -LiteralPath $Reference).Path
$Candidate = (Resolve-Path -LiteralPath $Candidate).Path
$Lab = (Resolve-Path -LiteralPath $Lab).Path
$CuteChess = (Resolve-Path -LiteralPath $CuteChess).Path
$refHash = (Get-FileHash -LiteralPath $Reference -Algorithm SHA256).Hash
$candHash = (Get-FileHash -LiteralPath $Candidate -Algorithm SHA256).Hash
if ($refHash -eq $candHash -and -not $AllowIdentical) { throw 'Engines are identical; use -AllowIdentical only for an explicit harness diagnostic.' }
if (-not $OutputDirectory) {
    $OutputDirectory = Join-Path $root ('artifacts\matches\' + (Get-Date -Format 'yyyyMMdd-HHmmss-fffffff'))
}
$OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $OutputDirectory) { throw "Refusing to reuse an existing run directory: $OutputDirectory" }
$parent = Split-Path -Parent $OutputDirectory
New-Item -ItemType Directory -Force -Path $parent | Out-Null
New-Item -ItemType Directory -Path $OutputDirectory | Out-Null
$epd = Join-Path $OutputDirectory 'openings.epd'
$openingArgs = @('openings','--seed',"$Seed",'--pairs',"$Pairs")
if ($OpeningPolicy -eq 'smoke16') { $openingArgs += @('--policy','smoke16') }
& $Lab @openingArgs | Set-Content -LiteralPath $epd -Encoding UTF8
if ($LASTEXITCODE -ne 0) { throw 'Opening generation failed' }
$lines = @(Get-Content -LiteralPath $epd)
if ($lines.Count -ne $Pairs) { throw 'Opening plan length mismatch' }
$pgn = Join-Path $OutputDirectory 'match.pgn'
$seconds = $SecondsPerMove.ToString('0.###',[Globalization.CultureInfo]::InvariantCulture)
$arguments = @(
    '-engine','name=Reference Coach3',"cmd=$Reference",'proto=uci',
    '-engine','name=Candidate Coach3',"cmd=$Candidate",'proto=uci',
    '-each',"st=$seconds","timemargin=$TimeMarginMs",'option.Hash=32','option.Threads=1',
    '-games','2','-rounds',"$Pairs",'-repeat','2',
    '-concurrency','1','-srand',"$Seed",'-maxmoves',"$MaxMoves",
    '-openings',"file=$epd",'format=epd','order=sequential',
    '-pgnout',"$pgn"
)
# CuteChess 1.5.1 rejects bare -debug; Coach's UCI debug command is a no-op.
if ($DebugProtocol) { $arguments = @('-debug','all') + $arguments }
$metadata = [ordered]@{
    createdUtc = [DateTime]::UtcNow.ToString('o')
    mode = $(if ($Run) { 'run' } else { 'dry-run' })
    reference = $Reference; referenceSha256 = $refHash
    candidate = $Candidate; candidateSha256 = $candHash
    labSha256 = (Get-FileHash -LiteralPath $Lab -Algorithm SHA256).Hash
    cuteChess = $CuteChess; cuteChessSha256 = (Get-FileHash -LiteralPath $CuteChess -Algorithm SHA256).Hash
    pairs = $Pairs; games = 2 * $Pairs; seed = $Seed
    fixedSecondsPerMove = $SecondsPerMove; maxMovesAdjudication = $MaxMoves
    hashMb = 32; threads = 1; concurrency = 1; ponder = $false; timeMarginMs = $TimeMarginMs
    pairedColors = $true; timingEligible = ([bool]$IdleConfirmed -and -not $Cloud)
    cloud = [bool]$Cloud; openingPolicyId = $OpeningPolicy; quietProtocol = [bool]$QuietProtocol
    debugProtocol = [bool]$DebugProtocol
    timestampPolicy = 'When DebugProtocol is enabled, receipt timestamps wrap CuteChess debug output; not engine-side clock measurements.'
    openingPolicy = $(if ($OpeningPolicy -eq 'smoke16') { 'Seeded shuffle of 16 distinct preregistered starts, no recycling; paired colors, EPD resets counters/history.' } else { 'Seeded shuffle of eight opening FENs; sequential pair plan; each played with colors swapped. EPD resets move counters/history.' })
    openingsSha256 = (Get-FileHash -LiteralPath $epd -Algorithm SHA256).Hash
    arguments = $arguments
}
$metadata | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'config.json') -Encoding UTF8
Write-Output "Prepared $($Pairs * 2) games, $Pairs paired openings, seed $Seed, concurrency 1."
Write-Output "Artifacts: $OutputDirectory"
if (-not $Run) { Write-Output 'DRY RUN: no engines or games launched. Add -Run -IdleConfirmed only on an idle machine.'; return }
$process = [Diagnostics.Process]::GetCurrentProcess()
$oldPriority = $process.PriorityClass
$transcript = $null
try {
    $process.PriorityClass = 'BelowNormal'
    if ($DebugProtocol) {
        $transcript = [IO.StreamWriter]::new((Join-Path $OutputDirectory 'protocol.jsonl'), $false)
        $watch = [Diagnostics.Stopwatch]::StartNew()
    }
    & $CuteChess @arguments 2>&1 | ForEach-Object {
        $line = $_.ToString()
        if ($transcript) {
            [ordered]@{ elapsedMs=$watch.Elapsed.TotalMilliseconds; receivedUtc=[DateTime]::UtcNow.ToString('o'); line=$line } |
                ConvertTo-Json -Compress | ForEach-Object { $transcript.WriteLine($_) }
            $transcript.Flush()
        }
        $line
    } | Tee-Object -FilePath (Join-Path $OutputDirectory 'match.log') | Where-Object {
        -not $QuietProtocol -or $_ -notmatch '^\d+\s+[<>]'
    }
    $exitCode = $LASTEXITCODE
    $completion = [ordered]@{ exitCode = $exitCode; finishedUtc = [DateTime]::UtcNow.ToString('o'); artifactValidation='pending'; independentValidation=$(if ($Cloud) { 'pending' } else { 'not-requested' }); artifactValidationScope='PGN headers/counts only' }
    $completion | ConvertTo-Json |
        Set-Content -LiteralPath (Join-Path $OutputDirectory 'completion.json') -Encoding UTF8
    if ($exitCode -ne 0) { throw "CuteChess failed ($exitCode); inspect match.log" }
    $summary = & (Join-Path $PSScriptRoot 'summarize-match.ps1') -Pgn $pgn -ExpectedPairs $Pairs
    $summary | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputDirectory 'results.json') -Encoding UTF8
    $completion.artifactValidation='passed'
    $completion | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputDirectory 'completion.json') -Encoding UTF8
    $summary | Format-List
}
finally {
    if ($transcript) { $transcript.Dispose() }
    $process.PriorityClass = $oldPriority
}
