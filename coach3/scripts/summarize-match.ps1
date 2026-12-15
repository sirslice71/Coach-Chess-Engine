param([Parameter(Mandatory=$true)][string]$Pgn,[Parameter(Mandatory=$true)][ValidateRange(1,1000)][int]$ExpectedPairs)
$ErrorActionPreference = 'Stop'
# Read only headers from controlled CuteChess output. CuteChess validates moves;
# this is a completion/pairing gate, not an independent PGN legality parser.
$games = @()
$current = @{}
foreach ($line in Get-Content -LiteralPath $Pgn) {
    if ($line -match '^\[(\w+) "(.*)"\]$') { $current[$matches[1]] = $matches[2] }
    elseif ([string]::IsNullOrWhiteSpace($line) -and $current.Count -gt 0) {
        $games += [PSCustomObject]$current
        $current = @{}
    }
}
if ($current.Count -gt 0) { $games += [PSCustomObject]$current }
if ($games.Count -ne 2 * $ExpectedPairs) { throw "Expected $($ExpectedPairs * 2) finished PGN games, got $($games.Count)." }
$wins=0; $losses=0; $draws=0
for ($i=0; $i -lt $games.Count; $i+=2) {
    $a=$games[$i]; $b=$games[$i+1]
    if ($a.White -ne $b.Black -or $a.Black -ne $b.White -or $a.White -eq $a.Black) { throw "Colors not swapped in pair $($i/2+1)." }
    $fenA = if ($a.FEN) { $a.FEN } else { 'startpos' }
    $fenB = if ($b.FEN) { $b.FEN } else { 'startpos' }
    if ($fenA -ne $fenB) { throw "Starting FEN differs in pair $($i/2+1)." }
    foreach ($g in @($a,$b)) {
        if (@('Reference Coach3','Candidate Coach3') -notcontains $g.White -or @('Reference Coach3','Candidate Coach3') -notcontains $g.Black) { throw 'Unexpected engine names in PGN.' }
        switch ($g.Result) {
            '1/2-1/2' { $draws++ }
            '1-0' { if ($g.White -eq 'Candidate Coach3') { $wins++ } else { $losses++ } }
            '0-1' { if ($g.Black -eq 'Candidate Coach3') { $wins++ } else { $losses++ } }
            default { throw "Unfinished/invalid PGN result: $($g.Result)" }
        }
    }
}
[PSCustomObject]@{ candidateWins=$wins; candidateLosses=$losses; draws=$draws; games=$games.Count;
    candidatePoints=$wins+0.5*$draws; candidateScorePercent=100*($wins+0.5*$draws)/$games.Count;
    pairedStartsAndColors='validated'; interpretation='Smoke result only; not an Elo or acceptance proof.' }
