$ErrorActionPreference = 'Stop'
function Assert-TtRow($Row) {
    foreach ($name in @('nodes','qnodes','gen_calls','tt_hits','tt_cutoffs','ttp_probes','ttp_empty','ttp_collisions','ttp_root_hits','ttp_depth_rejected','ttp_exact_cutoffs','ttp_lower_cutoffs','ttp_upper_cutoffs','ttp_bound_rejected','ttp_stores','ttp_empty_stores','ttp_same_key_stores','ttp_collision_stores')) {
        $text = [string]$Row.$name
        if ($text -notmatch '^\d+$') { throw "Missing/non-numeric TT field: $name" }
        [long]::Parse($text) | Out-Null
    }
    $classified = 0L
    foreach ($field in @('empty','collisions','root_hits','depth_rejected','exact_cutoffs','lower_cutoffs','upper_cutoffs','bound_rejected')) {
        $classified += [long]$Row.("ttp_$field")
    }
    if ($classified -ne [long]$Row.ttp_probes) { throw 'Probe partition mismatch.' }
    if ([long]$Row.ttp_probes - [long]$Row.ttp_empty - [long]$Row.ttp_collisions -ne [long]$Row.tt_hits) { throw 'Legacy hit counter mismatch.' }
    if ([long]$Row.ttp_exact_cutoffs + [long]$Row.ttp_lower_cutoffs + [long]$Row.ttp_upper_cutoffs -ne [long]$Row.tt_cutoffs) { throw 'Legacy cutoff counter mismatch.' }
    if ([long]$Row.ttp_empty_stores + [long]$Row.ttp_same_key_stores + [long]$Row.ttp_collision_stores -ne [long]$Row.ttp_stores) { throw 'Store partition mismatch.' }
    if ([long]$Row.qnodes -gt [long]$Row.nodes -or [long]$Row.ttp_probes -gt ([long]$Row.nodes - [long]$Row.qnodes) -or [long]$Row.tt_cutoffs -gt [long]$Row.gen_calls) { throw 'Invalid probe/generation denominator.' }
}
function Sum-TtRows($Rows) {
    $totals = [ordered]@{}
    foreach ($field in @('nodes','qnodes','gen_calls','tt_hits','tt_cutoffs','ttp_probes','ttp_empty','ttp_collisions','ttp_root_hits','ttp_depth_rejected','ttp_exact_cutoffs','ttp_lower_cutoffs','ttp_upper_cutoffs','ttp_bound_rejected','ttp_stores','ttp_empty_stores','ttp_same_key_stores','ttp_collision_stores')) {
        $sum = 0L
        foreach ($row in $Rows) { $sum += [long]$row.$field }
        $totals[$field] = $sum
    }
    return $totals
}
function Tt-Percent([long]$Numerator,[long]$Denominator) {
    if ($Denominator -eq 0) { return $null }
    return 100.0 * $Numerator / $Denominator
}
if ($env:GITHUB_ACTIONS -cne 'true') { throw 'This bounded TT diagnostic is GitHub Actions only.' }
$root = Split-Path -Parent $PSScriptRoot
$verified = Join-Path $root 'artifacts\throughput-cloud'
$manifestPath = Join-Path $verified 'manifest.json'
$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
if ((Get-Content -LiteralPath (Join-Path $verified 'status.txt') -Raw) -notmatch '^PASS:' -or $manifest.sourceCommit -cne $env:GITHUB_SHA -or $manifest.exactComparisons -ne 992) {
    throw 'Full exact verification must pass first.'
}
$output = Join-Path $root 'artifacts\tt-cloud'
if (Test-Path -LiteralPath $output) { throw 'Fresh TT output required.' }
New-Item -ItemType Directory -Path $output | Out-Null
$records = @()
$comparisons = 0
foreach ($variant in @('control','candidate','history-control','history-candidate')) {
    $executables = @{}
    foreach ($suffix in @('','-profile')) {
        $name = "$variant$suffix.exe"
        $path = Join-Path $verified "binaries\$name"
        $rows = @($manifest.binaries | Where-Object { (Split-Path -Leaf $_.Path) -ceq $name })
        if ($rows.Count -ne 1 -or (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -cne $rows[0].Hash) { throw "Unverified TT executable: $name" }
        $executables[$suffix] = $path
    }
    foreach ($depth in @(4,6)) {
        $plainPath = Join-Path $output "$variant-d$depth-plain.tsv"
        $profilePath = Join-Path $output "$variant-d$depth-profile.tsv"
        & $executables[''] suite $depth > $plainPath
        if ($LASTEXITCODE -ne 0) { throw 'Plain diagnostic failed.' }
        & $executables['-profile'] profile $depth > $profilePath
        if ($LASTEXITCODE -ne 0) { throw 'Profile diagnostic failed.' }
        $plain = @(Import-Csv -LiteralPath $plainPath -Delimiter ([char]9))
        $profile = @(Import-Csv -LiteralPath $profilePath -Delimiter ([char]9))
        if ($plain.Count -ne 20 -or $profile.Count -ne 20) { throw 'Wrong TT corpus size.' }
        if (@(Compare-Object $plain $profile -Property id,depth,nodes,score,bestmove,pv).Count) { throw 'TT profiling changed search fingerprints.' }
        $comparisons += 20
        foreach ($row in $profile) { Assert-TtRow $row }
        foreach ($scope in @('all','without-kiwipete')) {
            $selected = @($profile | Where-Object { $scope -eq 'all' -or $_.id -ne 'kiwipete' })
            $total = Sum-TtRows $selected
            if ($total.ttp_probes -le 0) { throw 'Diagnostic did not exercise TT probes.' }
            $records += [ordered]@{
                variant=$variant; depth=$depth; scope=$scope; positions=$selected.Count
                totals=$total
                hitPercentPerProbe=(Tt-Percent $total.tt_hits $total.ttp_probes)
                cutoffPercentPerProbe=(Tt-Percent $total.tt_cutoffs $total.ttp_probes)
                generationCallsAtTtCutoffsPercent=(Tt-Percent $total.tt_cutoffs $total.gen_calls)
                shallowPercentPerHit=(Tt-Percent $total.ttp_depth_rejected $total.tt_hits)
                rejectedBoundsPercentPerHit=(Tt-Percent $total.ttp_bound_rejected $total.tt_hits)
                collisionPercentPerProbe=(Tt-Percent $total.ttp_collisions $total.ttp_probes)
            }
        }
    }
}
$report = [ordered]@{
    status='PASS'; sourceCommit=$env:GITHUB_SHA
    verificationManifestSha256=(Get-FileHash -LiteralPath $manifestPath -Algorithm SHA256).Hash
    precedingExactComparisons=992; additionalProfileComparisons=$comparisons
    diagnosticDepths=@(4,6); coldHashMb=32
    featureContexts=[ordered]@{
        control=$manifest.controlFeatures; candidate=$manifest.candidateFeatures
        historyControl=$manifest.historyControlFeatures; historyCandidate=$manifest.historyCandidateFeatures
    }
    comparisons=$records
    interpretation='Counter diagnostics only. Instrumented elapsed times are not speed evidence. TT keys/bounds/order/history safety unchanged; no matches or default promotion.'
}
$report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $output 'tt-summary.json') -Encoding UTF8
$report | ConvertTo-Json -Depth 8
