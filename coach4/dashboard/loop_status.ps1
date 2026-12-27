# Share access with the controller, including replacement during a read.
$script:lastLoop = $null
function Read-LoopStatus([string]$Path) {
    try {
        $share = [IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete
        $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, $share)
        try {
            $reader = [IO.StreamReader]::new($stream, [Text.UTF8Encoding]::new($false,$true))
            try { $raw = $reader.ReadToEnd() } finally { $reader.Dispose() }
        } finally { $stream.Dispose() }
        $s = ConvertFrom-Json -InputObject $raw -ErrorAction Stop
        if ($s -isnot [pscustomobject] -or $s.stage -notin @('idle','selfplay','check','label','train','match','history','measure','done') -or
            $s.cycle -lt 1 -or !$s.phase -or !$s.updatedUtc -or $s.progress -isnot [pscustomobject] -or
            $s.lastResults -isnot [pscustomobject] -or $s.errors -isnot [array] -or $s.skippedStages -isnot [array] -or
            $null -eq $s.freeGB -or $null -eq $s.poolRows -or $null -eq $s.passesPerRow -or
            !$s.PSObject.Properties['actualShare'] -or !$s.PSObject.Properties['recipe'] -or !$s.PSObject.Properties['bestNet']) {
            throw 'Incomplete loop status'
        }
        foreach ($number in @($s.cycle,$s.poolRows,$s.passesPerRow,$s.freeGB)) {
            if ($number -isnot [ValueType] -or $number -is [bool] -or $number -lt 0) { throw 'Invalid loop counter' }
        }
        if ($null -ne $s.actualShare -and ($s.actualShare -isnot [ValueType] -or $s.actualShare -is [bool] -or $s.actualShare -lt 0 -or $s.actualShare -gt 1)) { throw 'Invalid share' }
        if ($null -ne $s.bestNet -and $s.bestNet -isnot [string]) { throw 'Invalid net' }
        if ($null -ne $s.recipe -and $s.recipe.name -isnot [string]) { throw 'Invalid recipe' }
        foreach ($result in @($s.lastResults.match,$s.lastResults.measure)) {
            if ($null -eq $result) { continue }
            if ($result.games -isnot [ValueType] -or !$result.verdict -or
                ($null -ne $result.elo -and ($result.elo -isnot [ValueType] -or $result.elo -is [bool]))) {
                throw 'Invalid loop result'
            }
        }
        $s.updatedUtc = ([datetimeoffset]$s.updatedUtc).UtcDateTime.ToString("yyyy-MM-ddTHH:mm:ssZ")
        $script:lastLoop = $s
        return @{ status=$s; warning='' }
    } catch {
        $missing = $_.Exception.GetBaseException() -is [IO.FileNotFoundException] -or $_.Exception.GetBaseException() -is [IO.DirectoryNotFoundException]
        $warning = if ($script:lastLoop) { 'Status unavailable. Showing last good update.' }
                   elseif ($missing) { '' } else { 'Waiting for a readable status file.' }
        return @{ status=$script:lastLoop; warning=$warning }
    }
}
