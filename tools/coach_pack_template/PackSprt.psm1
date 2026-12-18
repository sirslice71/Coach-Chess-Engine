Set-StrictMode -Version Latest
function Get-CoachSprtSpec([string]$TC) {
    $elo1 = switch ($TC) { '10+0.1' {5.0} '60+0.6' {3.0} default {throw "Unsupported SPRT clock: $TC"} }
    [pscustomobject]@{ Elo0=0.0; Elo1=$elo1; Alpha=0.05; Beta=0.05; Model='logistic'; Pentanomial=$true }
}
function Get-CoachSprtArgs($Spec) {
    if (-not $Spec.Pentanomial -or $Spec.Model -ne 'logistic' -or $Spec.Elo0 -ge $Spec.Elo1) { throw 'Invalid paired SPRT specification' }
    $inv=[Globalization.CultureInfo]::InvariantCulture
    @('-sprt',('elo0='+$Spec.Elo0.ToString($inv)),('elo1='+$Spec.Elo1.ToString($inv)),
        ('alpha='+$Spec.Alpha.ToString($inv)),('beta='+$Spec.Beta.ToString($inv)),'model=logistic')
}
function Get-CoachPackSummary([string]$LogPath,[string]$EventsPath,[int]$Cap=1500,[bool]$SprtEnabled=$true) {
    $text=Get-Content -LiteralPath $LogPath -Raw
    $scores=[regex]::Matches($text,'Games:\s*(\d+),.*?Points:\s*([\d.]+)\s*\(([\d.]+)\s*%\)')
    if (-not $scores.Count) { throw 'No completed-game score line in log' }
    $m=$scores[$scores.Count-1];$inv=[Globalization.CultureInfo]::InvariantCulture
    $games=[int]$m.Groups[1].Value;$points=[double]::Parse($m.Groups[2].Value,$inv)
    $pct=[double]::Parse($m.Groups[3].Value,$inv)
    if ($games -gt $Cap) { throw 'Game cap exceeded' }
    $reason=$null
    if (Test-Path -LiteralPath $EventsPath) {
        foreach ($line in [IO.File]::ReadLines($EventsPath)) {
            if ($line.Trim()) {
                $event=$line | ConvertFrom-Json
                if ($event.event -eq 'tournament_finished') { $reason=[string]$event.reason }
            }
        }
    }
    $verdict='INCOMPLETE';$detail='Interrupted or not finished; no SPRT verdict.'
    if ($SprtEnabled) {
        # Only machine events certify a native boundary crossing. The pinned version can
        # print "H1 was accepted" on a cap without crossing either boundary.
        if ($reason -eq 'sprt_h1') { $verdict='PASS';$detail='SPRT H1 accepted.' }
        elseif ($reason -eq 'sprt_h0') { $verdict='REJECT';$detail='SPRT H0 accepted.' }
        elseif ($games -eq $Cap -and $reason -and $reason -notmatch 'interrupt|abort|error|disconnect') {
            $verdict='INCONCLUSIVE';$detail='Game cap reached without SPRT boundary crossing.'
        }
    } elseif ($games -eq $Cap) {
        $verdict=if($points -gt $Cap/2.0){'PASS'}else{'REJECT'}
        $detail='Full fixed-length run; SPRT disabled.'
    }
    $elo=([regex]::Matches($text,'(?m)^\s*Elo:.*') | Select-Object -Last 1).Value
    $penta=([regex]::Matches($text,'(?m)^.*Ptnml\(0-2\):.*') | Select-Object -Last 1).Value
    $llrMatch=[regex]::Matches($text,'(?m)^\s*LLR:.*') | Select-Object -Last 1
    $llr=if($llrMatch){$llrMatch.Value}else{''}
    if (-not $penta -or -not $elo) { throw 'Missing pentanomial/Elo summary' }
    [pscustomobject]@{ Verdict=$verdict; Detail=$detail; Games=$games; Points=$points; ScorePercent=$pct;
        FinishReason=$reason; Elo=$elo.Trim(); Pentanomial=$penta.Trim(); LLR=$llr;
        ReleaseScoreGate=($games -eq 1500 -and $points -gt 750);
        ReleaseNote='SPRT PASS alone cannot authorize release; publisher requires full1500 W-D-L and computed points>750.' }
}
function Write-CoachPackSummary([string]$LogPath,[string]$EventsPath,[string]$OutputPath,[int]$Cap=1500,[bool]$SprtEnabled=$true) {
    $s=Get-CoachPackSummary $LogPath $EventsPath $Cap $SprtEnabled
    $lines=@("SPRT verdict: $($s.Verdict) - $($s.Detail)","Games: $($s.Games)/$Cap; points $($s.Points); score $($s.ScorePercent)%",
        $s.Elo,$s.Pentanomial,$s.LLR,"Release score gate: $($s.ReleaseScoreGate). $($s.ReleaseNote)")
    $lines | Set-Content -LiteralPath $OutputPath
    $s | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath ($OutputPath+'.json')
    $lines | ForEach-Object { Write-Host $_ }
    return $s
}
Export-ModuleMember -Function Get-CoachSprtSpec,Get-CoachSprtArgs,Get-CoachPackSummary,Write-CoachPackSummary
