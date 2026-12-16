$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -cne 'true') { throw 'TT-first diagnostic is cloud-only.' }
$root=Split-Path -Parent $PSScriptRoot
$verification=Join-Path $root 'artifacts\throughput-cloud'
$output=Join-Path $root 'artifacts\tt-first-cloud'
function Assert-OpportunityRow($Row) {
    $fields=@('main_sorts','main_moves','tt_first_eligible','tt_first_cutoffs','tt_first_tail_keys','root_eligible','root_cutoffs','root_tail_keys','null_eligible','null_cutoffs') | ForEach-Object { 'ttord_'+$_ }
    foreach ($field in $fields+@('order_calls','order_keys')) {
        if ([string]$Row.$field -notmatch '^\d+$') { throw "Invalid opportunity counter: $field" }
        [long]::Parse([string]$Row.$field) | Out-Null
    }
    if ([long]$Row.ttord_main_sorts -gt [long]$Row.order_calls -or [long]$Row.ttord_main_moves -gt [long]$Row.order_keys) { throw 'Main counters exceed actual ordering denominators.' }
    if ([long]$Row.ttord_main_moves -lt 2L*[long]$Row.ttord_main_sorts -or [long]$Row.ttord_main_moves -gt 256L*[long]$Row.ttord_main_sorts) { throw 'Nontrivial eager move count impossible.' }
    if ([long]$Row.ttord_tt_first_eligible -gt [long]$Row.ttord_main_sorts -or [long]$Row.ttord_tt_first_cutoffs -gt [long]$Row.ttord_tt_first_eligible) { throw 'TT-first opportunity partition impossible.' }
    if ([long]$Row.ttord_tt_first_tail_keys -lt [long]$Row.ttord_tt_first_cutoffs -or [long]$Row.ttord_tt_first_tail_keys -gt 255L*[long]$Row.ttord_tt_first_cutoffs -or [long]$Row.ttord_tt_first_tail_keys+[long]$Row.ttord_tt_first_cutoffs -gt [long]$Row.ttord_main_moves) { throw 'TT-first tail-key partition impossible.' }
    foreach ($kind in @('root','null')) {
        $eligible='ttord_'+$kind+'_eligible'; $cutoffs='ttord_'+$kind+'_cutoffs'
        if ([long]$Row.$eligible -gt [long]$Row.ttord_tt_first_eligible -or [long]$Row.$cutoffs -gt [long]$Row.$eligible -or [long]$Row.$cutoffs -gt [long]$Row.ttord_tt_first_cutoffs) { throw 'Root/null opportunity subset impossible.' }
    }
    if ([long]$Row.ttord_root_tail_keys -gt [long]$Row.ttord_tt_first_tail_keys -or [long]$Row.ttord_root_tail_keys -lt [long]$Row.ttord_root_cutoffs -or [long]$Row.ttord_root_tail_keys -gt 255L*[long]$Row.ttord_root_cutoffs) { throw 'Root tail-key subset impossible.' }
}
function Opportunity-Summary($Rows) {
    if (-not $Rows.Count) { throw 'Empty opportunity corpus.' }
    foreach ($row in $Rows) { Assert-OpportunityRow $row }
    $totals=[ordered]@{}
    foreach ($field in @('order_calls','order_keys','ttord_main_sorts','ttord_main_moves','ttord_tt_first_eligible','ttord_tt_first_cutoffs','ttord_tt_first_tail_keys','ttord_root_eligible','ttord_root_cutoffs','ttord_root_tail_keys','ttord_null_eligible','ttord_null_cutoffs')) {
        $totals[$field]=[long](($Rows | ForEach-Object { [long]$_.$field } | Measure-Object -Sum).Sum)
    }
    if ($totals.order_keys -le 0) { throw 'Opportunity key denominator is empty.' }
    [ordered]@{
        positions=$Rows.Count
        counters=$totals
        nonMainOrderingKeys=($totals.order_keys-$totals.ttord_main_moves)
        tailKeyOpportunityPercent=(100.0*$totals.ttord_tt_first_tail_keys/$totals.order_keys)
        mainKeySharePercent=(100.0*$totals.ttord_main_moves/$totals.order_keys)
        interpretation='Eager main-v-q keys and unused-tail exposure, not a CPU-time bound or expected speedup.'
    }
}
function Verified-Binary([string]$Name) {
    $path=Join-Path $verification "binaries\$Name.exe"
    $rows=@($manifest.binaries | Where-Object { (Split-Path -Leaf $_.Path) -ceq "$Name.exe" })
    if ($rows.Count -ne 1 -or (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -cne $rows[0].Hash) { throw 'Verified binary changed/missing.' }
    return $path
}
function Suite([string]$Name,[int]$Depth,[switch]$Profile) {
    $command=if ($Profile) { 'profile' } else { 'suite' }
    $path=Join-Path $output "$Name-d$Depth.tsv"
    & (Verified-Binary $Name) $command $Depth > $path
    if ($LASTEXITCODE -ne 0) { throw "Diagnostic suite failed: $Name depth$Depth" }
    $rows=@(Import-Csv -LiteralPath $path -Delimiter ([char]9))
    if ($rows.Count -ne 20 -or @($rows.id | Select-Object -Unique).Count -ne 20) { throw 'Diagnostic corpus size/IDs changed.' }
    return $rows
}
if (Test-Path -LiteralPath $output) { throw 'Fresh diagnostic output required.' }
New-Item -ItemType Directory -Path $output | Out-Null
$status=Join-Path $output 'status.txt'
'INCOMPLETE' | Set-Content -LiteralPath $status
try {
    $manifest=Get-Content -LiteralPath (Join-Path $verification 'manifest.json') -Raw | ConvertFrom-Json
    if ($manifest.sourceCommit -cne $env:GITHUB_SHA -or $manifest.experimentalFeature -cne 'tt-compact' -or $manifest.exactComparisons -ne 992 -or @($manifest.defaultFeatures).Count -ne 0 -or -not $manifest.normalizedBuildPath -or -not $manifest.walkValidation) { throw 'Diagnostic source/default/lineage mismatch.' }
    if (-not (Get-Content -LiteralPath (Join-Path $verification 'status.txt') -Raw).StartsWith('PASS:')) { throw 'Full source gate incomplete.' }
    $mined=Get-Content -LiteralPath (Join-Path $verification 'mined-verification.json') -Raw | ConvertFrom-Json
    if ($mined.status -cne 'PASS' -or $mined.additionalMinedExactChecks -ne 80) { throw 'Mined exact gate incomplete.' }
    $preferred=@('q-tactical-ordering','eval-tables','q-legal-probe','q-batch-filter','q-source-mask','packed-ordering')
    if (($manifest.controlFeatures -join ',') -cne ($preferred -join ',') -or ($manifest.historyControlFeatures -join ',') -cne (($preferred+@('pvs','quiet-history','movetime-overhead')) -join ',') -or ($manifest.candidateFeatures -join ',') -cne (($preferred+@('tt-compact')) -join ',')) { throw 'Primary diagnostic roles include unsupported feature mix.' }
    foreach ($file in $manifest.sourceFiles) {
        if ((Get-FileHash -LiteralPath $file.Path -Algorithm SHA256).Hash -cne $file.Hash) { throw 'Verified source changed.' }
    }
    $reports=@(); $checks=0
    foreach ($name in @('control','history-control','candidate','history-candidate')) {
        foreach ($depth in @(4,6)) {
            $plain=@(Suite $name $depth)
            $profile=@(Suite "$name-profile" $depth -Profile)
            if (@(Compare-Object $plain $profile -Property id,depth,nodes,score,bestmove,pv).Count) { throw 'Profile changed exact search fingerprint.' }
            $checks+=20
            foreach ($row in $profile) { Assert-OpportunityRow $row }
            $positions=@()
            for ($i=0; $i -lt 20; $i++) {
                if ($plain[$i].id -cne $profile[$i].id) { throw 'Profile position order changed.' }
                $row=$profile[$i]
                $ms=[double]::Parse($plain[$i].elapsed_ms,[Globalization.CultureInfo]::InvariantCulture)
                if ($ms -lt 0 -or [double]::IsNaN($ms) -or [double]::IsInfinity($ms)) { throw 'Invalid plain fixture duration.' }
                $positions+=[ordered]@{
                    id=$row.id; plainMs=$ms; short=($ms -lt 10)
                    totalOrderingKeys=[long]$row.order_keys
                    mainMoves=[long]$row.ttord_main_moves
                    ttFirstEligible=[long]$row.ttord_tt_first_eligible
                    ttFirstCutoffs=[long]$row.ttord_tt_first_cutoffs
                    unusedTailKeys=[long]$row.ttord_tt_first_tail_keys
                }
            }
            $reports+=[ordered]@{
                role=$name; primary=($name -in @('control','history-control')); depth=$depth
                whole=(Opportunity-Summary $profile)
                withoutKiwipete=(Opportunity-Summary @($profile | Where-Object { $_.id -ne 'kiwipete' }))
                nonShortPositionsWithOpportunities=@($positions | Where-Object { -not $_.short -and $_.unusedTailKeys -gt 0 }).Count
                positions=$positions
            }
        }
    }
    if ($checks -ne 160 -or $reports.Count -ne 8) { throw 'Diagnostic inventory changed.' }
    $primary=@($reports | Where-Object { $_.role -ceq 'history-control' -and $_.depth -eq 6 })
    if ($primary.Count -ne 1) { throw 'Primary decision context missing/duplicated.' }
    $chosen=$primary[0]
    $implement=($chosen.whole.tailKeyOpportunityPercent -ge 10.0 -and $chosen.withoutKiwipete.tailKeyOpportunityPercent -ge 10.0 -and $chosen.nonShortPositionsWithOpportunities -ge 6)
    [ordered]@{
        status='PASS'; sourceCommit=$env:GITHUB_SHA
        exactProfileComparisons=$checks; existingExactChecks=1072; engineBuilds=0; newGames=0
        primaryDecision=[ordered]@{
            shouldImplementDeferredTtTail=$implement
            requiredPercent=10.0; requiredNonShortFixtures=6
            wholePercent=$chosen.whole.tailKeyOpportunityPercent
            withoutKiwipetePercent=$chosen.withoutKiwipete.tailKeyOpportunityPercent
            nonShortFixtures=$chosen.nonShortPositionsWithOpportunities
            policy='Fixed prospective prioritization rule, not performance/strength acceptance; no outcome-based threshold change.'
        }
        roles=$reports
        interpretation='Profile-only main-order work opportunities. All algorithm/default policies unchanged; secondary compact parity roles are not independent evidence and never select the decision. Repeated source-gate timings do not replace original compact-TT evidence.'
    } | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath (Join-Path $output 'report.json') -Encoding UTF8
    'PASS: 160 profile parity checks and fixed opportunity decision; no policy change' | Set-Content -LiteralPath $status
    Get-Content -LiteralPath (Join-Path $output 'report.json')
}
catch { ('FAIL: '+$_.Exception.Message) | Set-Content -LiteralPath $status; throw }
