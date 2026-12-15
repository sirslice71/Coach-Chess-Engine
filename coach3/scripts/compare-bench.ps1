param(
    [Parameter(Mandatory=$true)][string]$Reference,
    [Parameter(Mandatory=$true)][string]$Candidate
)
$ErrorActionPreference = 'Stop'
$a = @(Import-Csv -LiteralPath $Reference -Delimiter "`t")
$b = @(Import-Csv -LiteralPath $Candidate -Delimiter "`t")
if ($a.Count -ne 12 -or $b.Count -ne 12) { throw 'Expected six perft and six search rows per file.' }
$differences = Compare-Object $a $b -Property kind,id,depth,nodes,bestmove,score
if ($differences) { $differences | Format-Table; throw 'Search/perft fingerprint changed.' }
$aSearch = ($a | Where-Object kind -eq 'search' | Measure-Object -Property ms -Sum).Sum
$bSearch = ($b | Where-Object kind -eq 'search' | Measure-Object -Property ms -Sum).Sum
[PSCustomObject]@{
    Fingerprint = 'All 12 rows identical excluding timing/NPS'
    ReferenceSearchMs = [Math]::Round($aSearch, 3)
    CandidateSearchMs = [Math]::Round($bSearch, 3)
    CandidateSpeedRatio = [Math]::Round($aSearch / $bSearch, 3)
    Note = 'One run is a snapshot, not a statistically established speed gain.'
}
