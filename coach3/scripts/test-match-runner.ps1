param([Parameter(Mandatory=$true)][string]$Engine,[Parameter(Mandatory=$true)][string]$Lab)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$testRoot = Join-Path $root ('artifacts\harness-tests\' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $testRoot | Out-Null
# Deliberately non-executable: a correct dry run must never launch this file.
$fakeCuteChess = Join-Path $testRoot 'must-not-be-executed.dat'
'Dry-run fixture, not a program.' | Set-Content -LiteralPath $fakeCuteChess
$run = Join-Path $testRoot 'preview'
$params = @{ Reference=$Engine; Candidate=$Engine; Lab=$Lab; CuteChess=$fakeCuteChess; Pairs=10; Seed=123; AllowIdentical=$true; OutputDirectory=$run }
& (Join-Path $PSScriptRoot 'match.ps1') @params | Out-Null
$config = Get-Content -LiteralPath (Join-Path $run 'config.json') -Raw | ConvertFrom-Json
if ($config.mode -ne 'dry-run' -or $config.games -ne 20 -or $config.concurrency -ne 1) { throw 'Incorrect dry-run configuration' }
if ($config.timingEligible -or -not $config.pairedColors -or $config.ponder) { throw 'Unsafe run flags' }
if ($config.debugProtocol -or @($config.arguments) -contains '-debug') { throw 'Debug logging must be opt-in' }
$argv = @($config.arguments)
if ($argv[[Array]::IndexOf($argv,'-repeat') + 1] -ne '2') { throw 'Opening pair repetition missing' }
if ($argv[[Array]::IndexOf($argv,'-games') + 1] -ne '2' -or $argv[[Array]::IndexOf($argv,'-rounds') + 1] -ne '10') { throw 'Game count wrong' }
if ($argv -contains 'tc=inf' -or $argv -contains '-pgn') { throw 'Invalid/obsolete CuteChess options' }
if (-not ($argv -contains '-pgnout') -or -not ($argv -contains 'st=1') -or -not ($argv -contains 'timemargin=100')) { throw 'Fixed-time, margin or PGN output missing' }
if (@(Get-Content -LiteralPath (Join-Path $run 'openings.epd')).Count -ne 10) { throw 'EPD plan missing' }
foreach ($name in @('match.pgn','match.log','completion.json','protocol.jsonl')) {
    if (Test-Path -LiteralPath (Join-Path $run $name)) { throw "Dry run unexpectedly created $name" }
}
$debugParams = $params.Clone()
$debugParams.OutputDirectory = Join-Path $testRoot 'debug-preview'
& (Join-Path $PSScriptRoot 'match.ps1') @debugParams -DebugProtocol | Out-Null
$debugConfig = Get-Content -LiteralPath (Join-Path $debugParams.OutputDirectory 'config.json') -Raw | ConvertFrom-Json
if (-not $debugConfig.debugProtocol -or @($debugConfig.arguments) -notcontains '-debug') { throw 'Debug protocol switch missing' }
if ($debugConfig.arguments[0] -ne '-debug' -or $debugConfig.arguments[1] -ne 'all') { throw 'This CuteChess build needs -debug all, not bare -debug' }
if (Test-Path -LiteralPath (Join-Path $debugParams.OutputDirectory 'protocol.jsonl')) { throw 'Dry run started protocol capture' }
$rejected = $false
try { & (Join-Path $PSScriptRoot 'match.ps1') @params -Run | Out-Null }
catch { if ($_.Exception.Message -notmatch 'IdleConfirmed') { throw }; $rejected = $true }
if (-not $rejected) { throw 'Timed match did not require idle confirmation' }
$rejected = $false
try { & (Join-Path $PSScriptRoot 'match.ps1') @params | Out-Null } catch { $rejected = $true }
if (-not $rejected) { throw 'Existing run directory was reused' }
$fixture = Join-Path $root 'tests\data\paired-headers.pgn'
$summary = & (Join-Path $PSScriptRoot 'summarize-match.ps1') -Pgn $fixture -ExpectedPairs 1
if ($summary.candidateWins -ne 1 -or $summary.candidateLosses -ne 0 -or $summary.draws -ne 1) { throw 'W/L/D summary wrong' }
if ($summary.candidateScorePercent -ne 75) { throw 'Score wrong' }
$bad = Join-Path $testRoot 'bad.pgn'
(Get-Content -LiteralPath $fixture -Raw).Replace('[Result "0-1"]','[Result "*"]') | Set-Content -LiteralPath $bad
$rejected = $false
try { & (Join-Path $PSScriptRoot 'summarize-match.ps1') -Pgn $bad -ExpectedPairs 1 | Out-Null } catch { $rejected=$true }
if (-not $rejected) { throw 'Unfinished game was scored' }
$rejected = $false
try { & (Join-Path $PSScriptRoot 'summarize-match.ps1') -Pgn $fixture -ExpectedPairs 2 | Out-Null } catch { $rejected=$true }
if (-not $rejected) { throw 'Missing games accepted' }
$badColors = Join-Path $testRoot 'bad-colors.pgn'
(Get-Content -LiteralPath $fixture -Raw).Replace('[Black "Candidate Coach3"]','[Black "Reference Coach3"]') | Set-Content -LiteralPath $badColors
$rejected = $false
try { & (Join-Path $PSScriptRoot 'summarize-match.ps1') -Pgn $badColors -ExpectedPairs 1 | Out-Null } catch { $rejected=$true }
if (-not $rejected) { throw 'Incorrect color pairing accepted' }
$badFen = Join-Path $testRoot 'bad-fen.pgn'
$fenTag = '[FEN "4k3/8/8/8/8/8/8/4K3 w - - 0 1"]'
(Get-Content -LiteralPath $fixture -Raw).Replace('[Result "0-1"]', ('[Result "0-1"]' + "`n" + $fenTag)) | Set-Content -LiteralPath $badFen
$rejected = $false
try { & (Join-Path $PSScriptRoot 'summarize-match.ps1') -Pgn $badFen -ExpectedPairs 1 | Out-Null } catch { $rejected=$true }
if (-not $rejected) { throw 'Different paired FENs accepted' }
$smokeParams = $params.Clone()
$smokeParams.OutputDirectory = Join-Path $testRoot 'smoke-preview'
$smokeParams.Pairs = 16
$smokeParams.Seed = 20261215
$smokeParams.SecondsPerMove = 0.2
$smokeParams.MaxMoves = 100
$smokeParams.OpeningPolicy = 'smoke16'
$smokeParams.TimeMarginMs = 20
& (Join-Path $PSScriptRoot 'match.ps1') @smokeParams -DebugProtocol -QuietProtocol | Out-Null
$smoke = Get-Content -LiteralPath (Join-Path $smokeParams.OutputDirectory 'config.json') -Raw | ConvertFrom-Json
if ($smoke.openingPolicyId -ne 'smoke16' -or $smoke.timeMarginMs -ne 20 -or $smoke.games -ne 32) { throw 'Smoke policy missing' }
$smokeRows = @(Get-Content -LiteralPath (Join-Path $smokeParams.OutputDirectory 'openings.epd'))
if ($smokeRows.Count -ne 16 -or @($smokeRows | Sort-Object -Unique).Count -ne 16) { throw 'Smoke opening plan recycled' }
if ($smoke.cloud -or $smoke.timingEligible -or $smoke.arguments -notcontains 'timemargin=20') { throw 'Smoke preview safety flags wrong' }
$badSmoke = $smokeParams.Clone()
$badSmoke.Pairs = 17
$badSmoke.OutputDirectory = Join-Path $testRoot 'bad-smoke'
$rejected = $false
$savedNativeExitCode = $global:LASTEXITCODE
try { & (Join-Path $PSScriptRoot 'match.ps1') @badSmoke | Out-Null } catch { $rejected = $true }
finally { $global:LASTEXITCODE = $savedNativeExitCode }
if (-not $rejected) { throw 'Smoke policy allowed recycled starts' }
$oldActions = $env:GITHUB_ACTIONS
try {
    $env:GITHUB_ACTIONS = 'false'
    $rejected = $false
    try { & (Join-Path $PSScriptRoot 'match.ps1') @smokeParams -Cloud | Out-Null }
    catch { if ($_.Exception.Message -notmatch 'GitHub Actions') { throw }; $rejected = $true }
    if (-not $rejected) { throw 'Cloud bypass accepted outside Actions' }
}
finally { $env:GITHUB_ACTIONS = $oldActions }
Write-Output 'Match runner: dry-run, paired-opening, idle guard, argument and artifact checks PASS. No games launched.'
