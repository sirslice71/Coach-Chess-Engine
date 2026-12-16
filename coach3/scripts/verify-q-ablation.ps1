param(
    [Parameter(Mandatory=$true)][string]$ReferenceRoot,
    [Parameter(Mandatory=$true)][string]$PreProbeRoot,
    [Parameter(Mandatory=$true)][string]$OptionRoot,
    [Parameter(Mandatory=$true)][string]$PlainRoot,
    [Parameter(Mandatory=$true)][string]$IsolatedRoot,
    [string]$OutputDirectory = 'artifacts\q-ablation',
    [switch]$Cloud
)
$ErrorActionPreference = 'Stop'

function Get-AblationPlan {
    $sources = @('reference','preprobe','option','plain','isolated')
    $history = 'q-tactical-ordering,eval-tables,pvs,quiet-history,movetime-overhead'
    $variants = @()
    foreach ($source in $sources) {
        $variants += [pscustomobject]@{ id="$source-o"; source=$source; context='ordinary'; features='' }
        $variants += [pscustomobject]@{ id="$source-h"; source=$source; context='history'; features=$history }
    }
    foreach ($source in @('option','plain','isolated')) {
        $variants += [pscustomobject]@{ id="$source-p"; source=$source; context='history'; features="$history,q-legal-probe" }
    }
    $variants += [pscustomobject]@{ id='repeat-o'; source='reference'; context='ordinary'; features='' }
    $variants += [pscustomobject]@{ id='repeat-h'; source='reference'; context='history'; features=$history }
    $makePair = {
        param($id,$reference,$candidate)
        [pscustomobject]@{ id=$id; reference=$reference; candidate=$candidate }
    }
    $canonical = @()
    foreach ($source in @('preprobe','option','plain','isolated')) {
        foreach ($suffix in @('o','h')) {
            $canonical += & $makePair "$source-$suffix-v-reference" "reference-$suffix" "$source-$suffix"
        }
    }
    foreach ($source in @('option','plain','isolated')) {
        $canonical += & $makePair "$source-probe-v-reference" 'reference-h' "$source-p"
    }
    $canonical += & $makePair 'aa-ordinary' 'reference-o' 'repeat-o'
    $canonical += & $makePair 'aa-history' 'reference-h' 'repeat-h'
    $timing = @($canonical)
    foreach ($suffix in @('o','h','p')) {
        $timing += & $makePair "option-v-plain-$suffix" "option-$suffix" "plain-$suffix"
        $timing += & $makePair "plain-v-isolated-$suffix" "plain-$suffix" "isolated-$suffix"
    }
    foreach ($source in @('option','plain','isolated')) {
        $timing += & $makePair "$source-probe-on" "$source-h" "$source-p"
    }
    [pscustomobject]@{ variants=$variants; canonical=$canonical; timing=$timing }
}

function Assert-Child([string]$Path, [string]$Parent) {
    $full = [IO.Path]::GetFullPath($Path)
    $base = [IO.Path]::GetFullPath($Parent).TrimEnd([char[]]@('\','/')) + [IO.Path]::DirectorySeparatorChar
    if (-not $full.StartsWith($base,[StringComparison]::OrdinalIgnoreCase)) { throw "Path must stay inside $base" }
}

function Assert-Rows($Left, $Right) {
    if ($Left.Count -ne 20 -or $Right.Count -ne 20) { throw 'Expected 20 fingerprint rows.' }
    if (@($Left.id | Select-Object -Unique).Count -ne 20 -or @($Right.id | Select-Object -Unique).Count -ne 20) { throw 'Duplicate corpus IDs.' }
    for ($i=0; $i -lt 20; $i++) {
        if ($Left[$i].id -cne $Right[$i].id) { throw 'Corpus row order changed.' }
    }
    if (@(Compare-Object $Left $Right -Property id,depth,nodes,score,bestmove,pv).Count) { throw 'Ablation search fingerprints differ.' }
}

if (-not $Cloud -or $env:GITHUB_ACTIONS -cne 'true') { throw 'This bounded ablation runs only on GitHub Actions with -Cloud.' }
$root = Split-Path -Parent $PSScriptRoot
$output = [IO.Path]::GetFullPath($OutputDirectory)
Assert-Child $output (Join-Path $root 'artifacts')
if (Test-Path -LiteralPath $output) { throw 'Refusing to reuse ablation output.' }
New-Item -ItemType Directory -Path $output -Force | Out-Null
$bins = Join-Path $output 'binaries'
New-Item -ItemType Directory -Path $bins | Out-Null
$stage = Join-Path $output 'source'
$status = Join-Path $output 'status.txt'
'INCOMPLETE' | Set-Content -LiteralPath $status
$roots = @{
    reference=(Resolve-Path -LiteralPath $ReferenceRoot).Path
    preprobe=(Resolve-Path -LiteralPath $PreProbeRoot).Path
    option=(Resolve-Path -LiteralPath $OptionRoot).Path
    plain=(Resolve-Path -LiteralPath $PlainRoot).Path
    isolated=(Resolve-Path -LiteralPath $IsolatedRoot).Path
}
$commits = @{
    reference='8955614f62dc195717c0a65777f275bfa1a17e56'
    preprobe='6e1498aa16291d9959b0f1079482979f0fe5682b'
    option='361b4b81e61c1ee315570069e959079e9f2df158'
    plain='214523a97ca770618a92ef2cde840b5327cf330b'
    isolated='422e88b94ebd0529e95f22e56008c4a59b46c1c8'
}
$cargo = (Get-Command cargo -ErrorAction Stop).Source
$process = [Diagnostics.Process]::GetCurrentProcess()
$priority = $process.PriorityClass
$environment = @{}
foreach ($name in @('CARGO_TARGET_DIR','CARGO_BUILD_JOBS','RUST_TEST_THREADS','RUSTFLAGS')) { $environment[$name] = [Environment]::GetEnvironmentVariable($name,'Process') }

function Invoke-Cargo([string[]]$Arguments, [string]$Name) {
    & $cargo @Arguments *> (Join-Path $output "$Name.log")
    if ($LASTEXITCODE -ne 0) {
        Get-Content -LiteralPath (Join-Path $output "$Name.log") -Tail 60 | ForEach-Object { Write-Host $_ }
        throw "Cargo failed: $Name"
    }
}

function Source-Inventory([string]$Directory) {
    $files = @('Cargo.toml','Cargo.lock') + @(Get-ChildItem -LiteralPath (Join-Path $Directory 'src') -Recurse -File -Filter '*.rs' | ForEach-Object { [IO.Path]::GetRelativePath($Directory,$_.FullName) })
    @($files | Sort-Object | ForEach-Object {
        [pscustomobject]@{ path=$_.Replace('\','/'); sha256=(Get-FileHash -LiteralPath (Join-Path $Directory $_) -Algorithm SHA256).Hash }
    })
}

function Suite([string]$Exe,[string]$Path) {
    & $Exe suite 5 > $Path
    if ($LASTEXITCODE -ne 0) { throw "Suite failed: $Path" }
    $rows = @(Import-Csv -LiteralPath $Path -Delimiter ([char]9))
    if ($rows.Count -ne 20) { throw 'Incomplete suite.' }
    return $rows
}

Push-Location -LiteralPath $root
try {
    $process.PriorityClass = 'BelowNormal'
    $env:CARGO_BUILD_JOBS = '1'
    $env:RUST_TEST_THREADS = '1'
    $env:RUSTFLAGS = ''
    if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $root 'target\ci' }
    $env:CARGO_TARGET_DIR = [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR)
    Assert-Child $env:CARGO_TARGET_DIR (Join-Path $root 'target')
    $inventory = @{}
    foreach ($name in @('reference','preprobe','option','plain','isolated')) {
        $actual = & git -C $roots[$name] rev-parse HEAD
        if ($LASTEXITCODE -ne 0 -or $actual.Trim() -cne $commits[$name]) { throw "Unexpected source commit: $name" }
        $inventory[$name] = @(Source-Inventory $roots[$name])
        if ((Get-FileHash -LiteralPath (Join-Path $roots[$name] 'Cargo.lock')).Hash -cne (Get-FileHash -LiteralPath (Join-Path $roots.reference 'Cargo.lock')).Hash) { throw 'Ablation dependency locks differ.' }
    }
    $current = @(Source-Inventory $root)
    if (@(Compare-Object $current $inventory.isolated -Property path,sha256).Count) { throw 'Current engine differs from tested isolated source.' }
    # Extract only the already-tested pure report functions, not the build harness body.
    $tokens=$null; $errors=$null
    $ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'verify-lazy-ordering.ps1'),[ref]$tokens,[ref]$errors)
    if ($errors.Count) { throw 'Report helper parse failure.' }
    $functions=@($ast.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -in @('Median','Position-Summary') },$true))
    if ($functions.Count -ne 2) { throw 'Report helpers missing/duplicated.' }
    . ([scriptblock]::Create(($functions | ForEach-Object { $_.Extent.Text }) -join [Environment]::NewLine))
    Invoke-Cargo @('build','--release','--locked','--bin','coach-lab') 'lab-build'
    $lab=Join-Path $bins 'coach-lab.exe'
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach-lab.exe') -Destination $lab
    $plan=Get-AblationPlan
    $manifest=@()
    $executables=@{}
    foreach ($variant in $plan.variants) {
        Assert-Child $stage $output
        if (Test-Path -LiteralPath $stage) {
            if ((Get-Item -LiteralPath $stage).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Staging path cannot be a link.' }
            Remove-Item -LiteralPath $stage -Recurse -Force
        }
        New-Item -ItemType Directory -Path $stage | Out-Null
        foreach ($file in @('Cargo.toml','Cargo.lock','src')) { Copy-Item -LiteralPath (Join-Path $roots[$variant.source] $file) -Destination $stage -Recurse }
        $staged=@(Source-Inventory $stage)
        if (@(Compare-Object $staged $inventory[$variant.source] -Property path,sha256).Count) { throw 'Staged source mismatch.' }
        $toml=Join-Path $stage 'Cargo.toml'
        Invoke-Cargo @('clean','--manifest-path',$toml,'-p','coach-engine') "$($variant.id)-clean"
        $arguments=@('build','--release','--locked','--manifest-path',$toml,'--bin','coach')
        if ($variant.features) { $arguments += @('--features',$variant.features) }
        Invoke-Cargo $arguments "$($variant.id)-build"
        $exe=Join-Path $bins "$($variant.id).exe"
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\coach.exe') -Destination $exe
        $executables[$variant.id]=$exe
        $manifest += [pscustomobject]@{
            id=$variant.id; source=$variant.source; commit=$commits[$variant.source]
            context=$variant.context; features=$variant.features
            sha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
            manifestPath=$toml; cleanPackage='coach-engine'; sourceFiles=$staged
        }
    }
    [ordered]@{ sourceCommit=$env:GITHUB_SHA; engineUnchangedFrom=$commits.isolated; labSha256=(Get-FileHash -LiteralPath $lab -Algorithm SHA256).Hash; variants=$manifest; canonicalPairs=$plan.canonical; timingPairs=$plan.timing; depth=5; walkSeed=20261215; timingEligible=$false } |
        ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $output 'manifest.json') -Encoding UTF8
    $exact=0
    foreach ($pair in $plan.canonical) {
        foreach ($depth in @(3,4,5)) {
            $directory=Join-Path $output "$($pair.id)-d$depth"
            & $lab compare $executables[$pair.reference] $executables[$pair.candidate] $directory --depth $depth *> "$directory.log"
            if ($LASTEXITCODE -ne 0) { throw "Exact comparison failed: $($pair.id)" }
            $exact+=20
        }
        foreach ($depth in @(4,5)) {
            $directory=Join-Path $output "$($pair.id)-walk-d$depth"
            & $lab compare-walks $executables[$pair.reference] $executables[$pair.candidate] $directory --depth $depth --seed 20261215 *> "$directory.log"
            if ($LASTEXITCODE -ne 0) { throw "Walk comparison failed: $($pair.id)" }
            $exact+=32
        }
    }
    if ($exact -ne 1612) { throw 'Ablation comparison count changed.' }
    Write-Output "$exact exact ablation comparisons PASS."
    $golden=@{
        ordinary=@(Suite $executables['reference-o'] (Join-Path $output 'ordinary-golden.tsv'))
        history=@(Suite $executables['reference-h'] (Join-Path $output 'history-golden.tsv'))
    }
    $contexts=@{}
    foreach ($variant in $plan.variants) { $contexts[$variant.id]=$variant.context }
    $results=@()
    foreach ($pair in $plan.timing) {
        $rounds=@(); $samples=@{}
        for ($round=0; $round -lt 7; $round++) {
            $rows=@{}
            $roles=if ($round % 2) { @('candidate','reference') } else { @('reference','candidate') }
            foreach ($role in $roles) {
                $id=$pair.$role
                $rows[$role]=@(Suite $executables[$id] (Join-Path $output "$($pair.id)-r$round-$role.tsv"))
                Assert-Rows $golden[$contexts[$id]] $rows[$role]
            }
            $totals=@{ reference=0.0; candidate=0.0 }
            $short=0
            for ($i=0; $i -lt 20; $i++) {
                $a=[double]::Parse($rows.reference[$i].elapsed_ms,[Globalization.CultureInfo]::InvariantCulture)
                $b=[double]::Parse($rows.candidate[$i].elapsed_ms,[Globalization.CultureInfo]::InvariantCulture)
                $totals.reference+=$a; $totals.candidate+=$b
                if ($a -lt 10 -or $b -lt 10) { $short++ }
                if ($round -gt 0) {
                    $id=$rows.reference[$i].id
                    if (-not $samples.ContainsKey($id)) { $samples[$id]=@() }
                    $samples[$id]+=[pscustomobject]@{ id=$id; referenceMs=$a; candidateMs=$b }
                }
            }
            if ($totals.candidate -le 0) { throw 'Nonpositive corpus time.' }
            $rounds += [pscustomobject]@{ round=$round; excludedWarmup=($round -eq 0); referenceMs=$totals.reference; candidateMs=$totals.candidate; ratio=($totals.reference/$totals.candidate); shortPairs=$short }
        }
        $measured=@($rounds | Where-Object { -not $_.excludedWarmup })
        $ratios=@($measured.ratio)
        $total=($measured.referenceMs | Measure-Object -Sum).Sum
        $positions=@(foreach ($id in @($samples.Keys | Sort-Object)) { Position-Summary -Samples @($samples[$id]) -ReferenceTotal $total })
        $results += [ordered]@{
            comparison=$pair.id; reference=$pair.reference; candidate=$pair.candidate
            medianRatio=(Median $ratios); minRatio=($ratios | Measure-Object -Minimum).Minimum; maxRatio=($ratios | Measure-Object -Maximum).Maximum
            candidateFasterRepeats=@($ratios | Where-Object { $_ -gt 1 }).Count
            perPosition=$positions; rounds=$rounds
        }
    }
    [ordered]@{
        recordedUtc=[DateTime]::UtcNow.ToString('o'); sourceCommit=$env:GITHUB_SHA
        exactComparisons=$exact; depth=5; measuredRepeats=6; excludedWarmups=1
        timingEligible=$false; normalizedBuildPath=$stage; comparisons=$results
        interpretation='Same-host normalized-manifest-path ablation with A/A rebuilds. Descriptive only; not proof of zero regression, authoritative hardware speed or Elo.'
    } | ConvertTo-Json -Depth 9 | Set-Content -LiteralPath (Join-Path $output 'ablation-timing.json') -Encoding UTF8
    "PASS: $exact exact comparisons; 15 normalized-path builds; 22 timing pairs; shared-host diagnostics only." | Set-Content -LiteralPath $status
    Get-Content -LiteralPath (Join-Path $output 'ablation-timing.json')
}
catch { ('FAIL: ' + $_.Exception.Message) | Set-Content -LiteralPath $status; throw }
finally {
    foreach ($name in $environment.Keys) { [Environment]::SetEnvironmentVariable($name,$environment[$name],'Process') }
    $process.PriorityClass=$priority
    Pop-Location
}
