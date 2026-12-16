param([ValidateSet('q-legal-probe','packed-ordering','king-capture-ordering')][string]$Experiment='q-legal-probe')
$ErrorActionPreference = 'Stop'
function Smoke-Features([string]$Treatment) {
    $reference=@('q-tactical-ordering','eval-tables','pvs','quiet-history','movetime-overhead')
    if ($Treatment -eq 'packed-ordering') {
        $reference=@('q-tactical-ordering','eval-tables','q-legal-probe','q-batch-filter','q-source-mask','pvs','quiet-history','movetime-overhead')
    } elseif ($Treatment -eq 'king-capture-ordering') {
        $reference=@('q-tactical-ordering','eval-tables','q-legal-probe','q-batch-filter','q-source-mask','packed-ordering','pvs','quiet-history','movetime-overhead')
    } elseif ($Treatment -ne 'q-legal-probe') {
        throw 'Unsupported single smoke treatment.'
    }
    [pscustomobject]@{ reference=$reference; candidate=($reference+@($Treatment)) }
}
if ($env:GITHUB_ACTIONS -cne 'true') { throw 'This bounded smoke runner is GitHub Actions only.' }
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    $verification = Join-Path $root 'artifacts\throughput-cloud'
    $manifestPath = Join-Path $verification 'manifest.json'
    $status = Get-Content -LiteralPath (Join-Path $verification 'status.txt') -Raw
    if ($status -notmatch '^PASS:') { throw 'Full verification did not pass; no games allowed.' }
    $manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
    if ($manifest.sourceCommit -cne $env:GITHUB_SHA -or $manifest.exactComparisons -ne 992 -or
        -not $manifest.walkValidation -or -not $manifest.normalizedBuildPath -or
        @($manifest.defaultFeatures).Count -ne 0 -or $manifest.experimentalFeature -cne $(if ($Experiment -eq 'king-capture-ordering') { 'tt-compact' } else { $Experiment })) {
        throw 'Verification manifest does not identify the required source/default/exact gate.'
    }
    if ($Experiment -in @('packed-ordering','king-capture-ordering')) {
        $mined=Get-Content -LiteralPath (Join-Path $verification 'mined-verification.json') -Raw | ConvertFrom-Json
        if ($mined.status -cne 'PASS' -or $mined.additionalMinedExactChecks -ne 80 -or $mined.seed -ne 20261215) { throw 'Packed smoke requires all80 mined exact checks.' }
    }
    $features=Smoke-Features $Experiment
    $referenceFeatures=$features.reference
    $candidateFeatures=$features.candidate
    function Assert-Features($Actual,$Expected) {
        if (@($Actual).Count -ne $Expected.Count -or
            (@($Actual | Sort-Object) -join ',') -cne (@($Expected | Sort-Object) -join ',')) {
            throw 'Unexpected smoke feature context.'
        }
    }
    Assert-Features $manifest.historyControlFeatures $referenceFeatures
    if ($Experiment -eq 'king-capture-ordering') {
        $kingDirectory=Join-Path $root 'artifacts\king-ordering-cloud'
        $kingManifestPath=Join-Path $kingDirectory 'manifest.json'
        $kingManifest=Get-Content -LiteralPath $kingManifestPath -Raw | ConvertFrom-Json
        $kingChecks=Get-Content -LiteralPath (Join-Path $kingDirectory 'verification.json') -Raw | ConvertFrom-Json
        if (-not (Get-Content -LiteralPath (Join-Path $kingDirectory 'status.txt') -Raw).StartsWith('PASS: 200 exact + 264 policy checks') -or
            $kingChecks.status -cne 'PASS' -or $kingChecks.sourceCommit -cne $env:GITHUB_SHA -or
            $kingChecks.transparentChecks -ne 1072 -or $kingChecks.additionalExactChecks -ne 200 -or $kingChecks.independentPolicyChecks -ne 264 -or
            $kingChecks.rawScoreChecks -ne 160 -or $kingChecks.profilePlainChecks -ne 120 -or $kingChecks.defaultFeatures.Count -ne 0 -or
            $kingManifest.sourceCommit -cne $env:GITHUB_SHA -or $kingManifest.defaultFeatures.Count -ne 0 -or
            $kingManifest.normalizedInputs.Count -ne 4 -or $kingManifest.binaries.Count -ne 5 -or
            $kingManifest.referenceCommit -cne '620216d0b14b83e98c08e9fe742ebf6badc3bb13') { throw 'Required complete king policy/provenance gate missing.' }
        $candidateInput=@($kingManifest.normalizedInputs | Where-Object { $_.name -ceq 'history-candidate' })
        if ($candidateInput.Count -ne 1) { throw 'King candidate input role missing/duplicate.' }
        Assert-Features @($candidateInput[0].features -split ',') $candidateFeatures
        # Full pipeline candidate is compactTT, NOT the intended match treatment.
        Assert-Features $manifest.historyCandidateFeatures @($referenceFeatures+@('tt-compact'))
    } else {
        Assert-Features $manifest.historyCandidateFeatures $candidateFeatures
    }
    foreach ($item in @($manifest.sourceFiles)) {
        if (-not (Test-Path -LiteralPath $item.Path -PathType Leaf) -or
            (Get-FileHash -LiteralPath $item.Path -Algorithm SHA256).Hash -cne $item.Hash) {
            throw "Verified source changed or missing: $($item.Path)"
        }
    }
    function Verified-Binary([string]$Name,$Bundle=$manifest,[string]$Directory=$verification) {
        $path = Join-Path $Directory "binaries\$Name"
        $rows = @($Bundle.binaries | Where-Object { (Split-Path -Leaf $_.Path) -ceq $Name })
        if ($rows.Count -ne 1 -or (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -cne $rows[0].Hash) {
            throw "Missing/changed verified binary: $Name"
        }
        return $path
    }
    $reference = Verified-Binary 'history-control.exe'
    $candidate = if ($Experiment -eq 'king-capture-ordering') { Verified-Binary 'history-candidate.exe' $kingManifest $kingDirectory } else { Verified-Binary 'history-candidate.exe' }
    $lab = Verified-Binary 'coach-lab.exe'
    $tools = Join-Path $root 'artifacts\cloud-tools'
    if (Test-Path -LiteralPath $tools) { throw 'Refusing to reuse tool staging directory.' }
    New-Item -ItemType Directory -Path $tools | Out-Null
    $archive = Join-Path $tools 'cutechess-1.5.1-win64.zip'
    $url = 'https://github.com/cutechess/cutechess/releases/download/v1.5.1/cutechess-1.5.1-win64.zip'
    $expectedHash = '048942ca3473db860cb914fe94108da37051f693f47e368688ec6ec450f924bc'
    if ($expectedHash.Length -ne 64) { throw 'Invalid tool pin.' }
    Invoke-WebRequest -Uri $url -OutFile $archive
    if ((Get-Item -LiteralPath $archive).Length -ne 37987786 -or
        (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ine $expectedHash) {
        throw 'CuteChess release archive size/hash mismatch; refusing extraction/execution.'
    }
    Expand-Archive -LiteralPath $archive -DestinationPath (Join-Path $tools 'cutechess')
    $managers = @(Get-ChildItem -LiteralPath (Join-Path $tools 'cutechess') -Filter 'cutechess-cli.exe' -File -Recurse)
    if ($managers.Count -ne 1) { throw 'Expected exactly one pinned CuteChess CLI.' }
    $output = Join-Path $root 'artifacts\cloud-smoke'
    & (Join-Path $PSScriptRoot 'match.ps1') -Reference $reference -Candidate $candidate -Lab $lab -CuteChess $managers[0].FullName -Pairs 16 -SecondsPerMove 0.2 -MaxMoves 100 -Seed 20261215 -OpeningPolicy smoke16 -TimeMarginMs 20 -Run -Cloud -DebugProtocol -QuietProtocol -OutputDirectory $output
    [ordered]@{
        sourceCommit=$env:GITHUB_SHA
        engineSourceCommit=$(if ($Experiment -eq 'king-capture-ordering') { 'c0201749e6bcf4f7d99a7f4d690a2e299ceeed82' } elseif ($Experiment -eq 'packed-ordering') { '500c60871c3f1d763d17d3f5b2e07ca9cfc1eebc' } else { 'c8a9ae2771c95870a14cef698fabb95fef687dc5' })
        experiment=$Experiment
        additionalMinedExactComparisons=$(if ($Experiment -in @('packed-ordering','king-capture-ordering')) { 80 } else { 0 })
        openingReuseNote=$(if ($Experiment -eq 'king-capture-ordering') { 'Same16 starts as prior probe/packed smokes; king audit mined packed games. Controlled smoke, NOT held-out strength evidence.' } elseif ($Experiment -eq 'packed-ordering') { 'Same16 starts as prior q-probe smoke; not a new held-out sample.' } else { 'Original prospective16-start probe policy.' })
        kingVerificationManifestSha256=$(if ($Experiment -eq 'king-capture-ordering') { (Get-FileHash -LiteralPath $kingManifestPath -Algorithm SHA256).Hash } else { $null })
        kingPolicyChecks=$(if ($Experiment -eq 'king-capture-ordering') { $kingChecks } else { $null })
        verificationManifestSha256=(Get-FileHash -LiteralPath $manifestPath -Algorithm SHA256).Hash
        exactComparisons=$manifest.exactComparisons
        defaultFeatures=@()
        referenceFeatures=$referenceFeatures
        candidateFeatures=$candidateFeatures
        managerVersion='1.5.1'; managerAssetUrl=$url; managerAssetId=447299570
        managerArchiveSha256=$expectedHash; managerArchiveBytes=37987786
        managerExecutableSha256=(Get-FileHash -LiteralPath $managers[0].FullName -Algorithm SHA256).Hash
        pythonVersion=(& python --version | Out-String).Trim()
        rulesLibrary='chess==1.11.2'
        toolLicensing='External GPL test tools only; no implementation copied into the MIT engine and no tool binaries uploaded.'
        interpretation='Preregistered 32-game smoke, not Elo or acceptance. Hosted timings diagnostic only.'
    } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $output 'provenance.json') -Encoding UTF8
    & python (Join-Path $PSScriptRoot 'validate_cloud_smoke.py') $output
    if ($LASTEXITCODE -ne 0) { throw 'Independent match/clock/protocol validation failed; no acceptance.' }
}
finally { Pop-Location }
