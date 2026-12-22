# Generic Windows build. x86-64-v3 is reserved for SIMD CI diagnostics.
param(
    [switch]$SirApproved,
    [switch]$BuildOnly,
    [string]$BestNetFile = 'G:\coach4\coach4\pack\BEST_NET.txt',
    [string]$TC = '10+0.1',
    [int]$Pairs = 750,
    [int]$Concurrency = 4,
    [string]$FastChess = '',
    [string]$Book = '',
    [string]$RecordRoot = ''
)
$ErrorActionPreference = 'Stop'
if (-not $BuildOnly -and -not $SirApproved) { throw 'Match requires -SirApproved.' }
if ($Pairs -lt 1 -or $Concurrency -lt 1) { throw 'Pairs and Concurrency must be positive.' }
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $here '..\..')).Path
if (-not $RecordRoot) { $RecordRoot = Join-Path $here ('matches\nnuelazy-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff')) }
if (Test-Path -LiteralPath $RecordRoot) { throw "Refusing to overwrite record folder: $RecordRoot" }

function Wait-Idle {
    $quietSince = $null
    $lastPrint = [datetime]::MinValue
    while ($true) {
        $busy = @(Get-CimInstance Win32_Process | Where-Object {
            $_.ProcessId -ne $PID -and (
                $_.Name -match '^(fastchess|cargo|rustc|coach4-trainer|coach4-datagen|coach4-spsa|loss_miner)(\.exe)?$' -or
                $_.CommandLine -match 'run_(clocklead_gauntlet|pack|nnue_pack|net_vs_net|calibration|tune_check|search_tune|loss_mining|datagen)\.ps1|overnight\.ps1|verify\.py|make_release\.py|build_pgo\.py|training_totals\.py|RELABEL_FINETUNE_LATEST'
            )
        })
        if ($busy.Count) { $quietSince = $null }
        elseif ($null -eq $quietSince) { $quietSince = Get-Date }
        if ($quietSince -and ((Get-Date) - $quietSince).TotalSeconds -ge 180) { return }
        if (((Get-Date) - $lastPrint).TotalSeconds -ge 60) {
            if ($busy.Count) { Write-Host ('Waiting for: ' + (($busy | ForEach-Object { "$($_.Name) PID $($_.ProcessId)" }) -join ', ')) }
            else { Write-Host 'Waiting for 3 straight idle minutes.' }
            $lastPrint = Get-Date
        }
        Start-Sleep -Seconds 5
    }
}
if (-not $BuildOnly) { Wait-Idle }
New-Item -ItemType Directory -Path $RecordRoot -Force | Out-Null
$RecordRoot = (Resolve-Path -LiteralPath $RecordRoot).Path
$target = Join-Path $RecordRoot 'target'
$buildArgs = @('build', '--release', '--locked', '--verbose', '--manifest-path',
    (Join-Path $repo 'coach3\Cargo.toml'), '--features', 'coach4-nnue',
    '--bin', 'coach2-uci', '--target-dir', $target)
$saved = @{}
# Remove process-level Rust flag overrides, including target-specific variants.
$flagVars = @('RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CARGO_BUILD_RUSTFLAGS') +
    @(Get-ChildItem Env: | Where-Object { $_.Name -match '^CARGO_TARGET_.*_RUSTFLAGS$' } | ForEach-Object Name)
try {
    foreach ($name in ($flagVars | Select-Object -Unique)) {
        $saved[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $null, 'Process')
    }
    Push-Location $repo
    try {
        $savedPreference = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        & cargo @buildArgs 2>&1 | ForEach-Object { "$_" } |
            Tee-Object -FilePath (Join-Path $RecordRoot 'build.log')
        $ErrorActionPreference = $savedPreference
        if ($LASTEXITCODE -ne 0) { throw "Generic build failed: $LASTEXITCODE" }
    } finally { $ErrorActionPreference = $savedPreference; Pop-Location }
} finally {
    foreach ($name in $saved.Keys) { [Environment]::SetEnvironmentVariable($name, $saved[$name], 'Process') }
}
$buildLog = Get-Content -LiteralPath (Join-Path $RecordRoot 'build.log') -Raw
# A Cargo config can still inject flags after environment overrides are removed.
# Fail closed rather than call a non-generic executable portable.
if ($buildLog -match 'target-cpu|target-feature') {
    throw 'Cargo configuration injected non-generic CPU flags. See build.log; no match started.'
}
$exe = Join-Path $target 'release\coach2-uci.exe'
$sha = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
$record = [ordered]@{
    commit = (& git -C $repo rev-parse HEAD).Trim()
    cargoArguments = $buildArgs
    rustflags = $null
    cargoEncodedRustflags = $null
    genericBuild = $true
    compiler = (& rustc -vV) -join "`n"
    exe = $exe
    exeSha256 = $sha
    buildLog = 'build.log (exact rustc invocations, including dependency flags)'
    tc = $TC
    pairs = $Pairs
    concurrency = $Concurrency
    candidateOption = 'NNUELazy=true'
    baselineOption = 'NNUELazy=false'
}
$recordFile = Join-Path $RecordRoot 'BUILD-RECORD.json'
$record | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $recordFile -Encoding UTF8
Write-Host "Generic build SHA-256: $sha"
Write-Host "Build flags: cargo $($buildArgs -join ' '); RUSTFLAGS unset"
Write-Host "Match record: $recordFile"
if ($BuildOnly) { return }
Wait-Idle
# Read and freeze the current best only after the build and final idle wait.
$entry = (Get-Content -LiteralPath $BestNetFile -TotalCount 1).Trim()
$net = if ([IO.Path]::IsPathRooted($entry)) { $entry } else { Join-Path (Split-Path -Parent $BestNetFile) $entry }
if (-not (Test-Path -LiteralPath $net -PathType Leaf)) { throw "Best net is missing: $net" }
$snapshot = Join-Path $RecordRoot 'net.bin'
Copy-Item -LiteralPath $net -Destination $snapshot
$record['netSha256'] = (Get-FileHash -LiteralPath $snapshot -Algorithm SHA256).Hash.ToLowerInvariant()
$record | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $recordFile -Encoding UTF8
Write-Host "Net SHA-256: $($record.netSha256)"
& (Join-Path $here 'run_pack.ps1') -TC $TC -Pairs $Pairs -Concurrency $Concurrency `
    -CandidateExe $exe -BaselineExe $exe -CandidateName 'nnuelazy-on' -BaselineName 'nnuelazy-off' `
    -CandidateOption "NNUELazy=true;EvalFile=$snapshot" -BaselineOption "NNUELazy=false;EvalFile=$snapshot" `
    -Tag 'nnuelazy' -OutRoot $RecordRoot -FastChess $FastChess -Book $Book -Unattended -SkipCheck
