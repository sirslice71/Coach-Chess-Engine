# PC health for the dashboard (Sir, Dec 20): CPU and GPU use, temperatures,
# memory, disk space and the programs using the CPU, read every updater cycle.
# Read-only and light: a few CIM queries, one nvidia-smi call and Get-Process.
# Works in Windows PowerShell 5.1 and PowerShell 7; parts that need Windows or
# an NVIDIA card say why they are missing instead.

$script:pcPrev = $null          # last Get-Process sample, for CPU % per program
$script:pcHistory = @()         # last samples, for "stays near 100%"
$script:pcSmi = $null           # nvidia-smi path, looked up once

function Test-OnWindows { return ($env:OS -eq "Windows_NT") }

function Find-NvidiaSmi {
    if ($script:pcSmi -ne $null) { return $script:pcSmi }
    $script:pcSmi = ""
    $cmd = Get-Command "nvidia-smi" -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd) { $script:pcSmi = $cmd.Source }
    elseif (Test-OnWindows) {
        foreach ($p in @((Join-Path $env:WINDIR "System32\nvidia-smi.exe"), (Join-Path $env:ProgramFiles "NVIDIA Corporation\NVSMI\nvidia-smi.exe"))) {
            if ($p -and (Test-Path -LiteralPath $p)) { $script:pcSmi = $p; break }
        }
    }
    return $script:pcSmi
}

function Get-GpuHealth {
    $smi = Find-NvidiaSmi
    if (-not $smi) { return [pscustomobject]@{ available = $false; reason = "nvidia-smi not found (it comes with the NVIDIA driver)." } }
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = $smi
    $psi.Arguments = "--query-gpu=name,utilization.gpu,temperature.gpu,memory.used,memory.total,power.draw,power.limit,fan.speed --format=csv,noheader,nounits"
    $psi.UseShellExecute = $false; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true; $psi.CreateNoWindow = $true
    try {
        $proc = [Diagnostics.Process]::Start($psi)
        $out = $proc.StandardOutput.ReadToEndAsync()
        if (-not $proc.WaitForExit(8000)) { try { $proc.Kill() } catch { }; throw "nvidia-smi took over 8 s" }
        $proc.WaitForExit()
        $line = @($out.Result -split "`n" | Where-Object { $_.Trim() })[0]
    } catch { return [pscustomobject]@{ available = $false; reason = "nvidia-smi failed: $($_.Exception.Message)" } }
    if (-not $line) { return [pscustomobject]@{ available = $false; reason = "nvidia-smi gave no GPU." } }
    $f = @($line -split ',' | ForEach-Object { $_.Trim() })
    $num = {
        param($s)
        $v = 0.0
        if ([double]::TryParse($s, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$v)) { return $v }
        return $null
    }
    return [pscustomobject]@{
        available = $true; name = $f[0]
        util = (& $num $f[1]); temp = (& $num $f[2])
        memUsedMB = (& $num $f[3]); memTotalMB = (& $num $f[4])
        powerW = (& $num $f[5]); powerLimitW = (& $num $f[6]); fan = (& $num $f[7])
    }
}

function Get-CpuTemperature {
    # Windows gives the ACPI thermal zone to normal programs on many PCs; the
    # CPU cores' own sensors need admin or a tool like LibreHardwareMonitor.
    try {
        $z = @(Get-CimInstance Win32_PerfFormattedData_Counters_ThermalZoneInformation -ErrorAction Stop)
        $best = $null
        foreach ($t in $z) {
            $k = $null
            if ($t.HighPrecisionTemperature) { $k = [double]$t.HighPrecisionTemperature / 10.0 } elseif ($t.Temperature) { $k = [double]$t.Temperature }
            if ($k -and $k -gt 200) { $c = [math]::Round($k - 273.15, 1); if ($best -eq $null -or $c -gt $best) { $best = $c } }
        }
        if ($best -ne $null) { return [pscustomobject]@{ available = $true; celsius = $best; source = "ACPI thermal zone (the board's sensor, not the CPU cores' own)" } }
    } catch { }
    return [pscustomobject]@{ available = $false; reason = "Windows only gives the CPU temperature to programs run as administrator or to tools like LibreHardwareMonitor." }
}

function Get-PcHealth {
    $now = Get-Date
    $win = Test-OnWindows
    $logical = [Environment]::ProcessorCount
    $cpu = [ordered]@{ available = $false; reason = "CPU use is read on Windows only." }
    $ram = $null
    $disks = @()
    if ($win) {
        try {
            $load = @(Get-CimInstance Win32_Processor -ErrorAction Stop | ForEach-Object { $_.LoadPercentage } | Where-Object { $_ -ne $null })
            $cpu = [ordered]@{ available = $true; total = $(if ($load.Count) { [int][math]::Round(($load | Measure-Object -Average).Average) } else { $null }); logical = $logical }
            try {
                $cores = @(Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -ErrorAction Stop | Where-Object { $_.Name -ne "_Total" } | ForEach-Object { [int]$_.PercentProcessorTime })
                if ($cores.Count) {
                    $cpu.coreMax = ($cores | Measure-Object -Maximum).Maximum
                    $cpu.coresBusy = @($cores | Where-Object { $_ -ge 90 }).Count
                    $cpu.cores = $cores.Count
                }
            } catch { }
        } catch { $cpu = [ordered]@{ available = $false; reason = "Win32_Processor could not be read: $($_.Exception.Message)" } }
        try {
            $os = Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
            $ram = [pscustomobject]@{ totalGB = [math]::Round($os.TotalVisibleMemorySize / 1MB, 1); usedGB = [math]::Round(($os.TotalVisibleMemorySize - $os.FreePhysicalMemory) / 1MB, 1) }
        } catch { }
        foreach ($d in @("C:\", "G:\")) {
            try {
                $di = New-Object IO.DriveInfo $d
                if ($di.IsReady) { $disks += [pscustomobject]@{ drive = $d.TrimEnd('\'); freeGB = [math]::Round($di.AvailableFreeSpace / 1GB, 1); totalGB = [math]::Round($di.TotalSize / 1GB, 1) } }
            } catch { }
        }
    }
    # CPU % per program from the change in its CPU time since the last cycle.
    $sample = @{}
    $procs = @()
    foreach ($p in Get-Process -ErrorAction SilentlyContinue) {
        $t = $null
        try { $t = $p.TotalProcessorTime.TotalSeconds } catch { }
        if ($t -eq $null) { continue }
        $sample[$p.Id] = @{ Name = $p.ProcessName; Cpu = $t; Mem = $p.WorkingSet64 }
    }
    if ($script:pcPrev) {
        $secs = ($now - $script:pcPrev.Time).TotalSeconds
        if ($secs -gt 1) {
            $byName = @{}
            foreach ($id in $sample.Keys) {
                $s = $sample[$id]
                if (-not $script:pcPrev.Procs.ContainsKey($id)) { continue }
                $d = $s.Cpu - $script:pcPrev.Procs[$id].Cpu
                if ($d -lt 0) { continue }
                $n = $s.Name
                if (-not $byName.ContainsKey($n)) { $byName[$n] = @{ cpu = 0.0; mem = [long]0; count = 0 } }
                $byName[$n].cpu += $d; $byName[$n].mem += $s.Mem; $byName[$n].count++
            }
            foreach ($n in $byName.Keys) {
                if ($n -eq "Idle" -or $n -eq "System Idle Process") { continue }
                $pct = 100.0 * $byName[$n].cpu / ($secs * $logical)
                $procs += [pscustomobject]@{
                    name = $n; cpu = [math]::Round($pct, 1); memMB = [math]::Round($byName[$n].mem / 1MB); count = $byName[$n].count
                    coach = ($n -match '^(fastchess|coach|stockfish|bullet|cargo|rustc)')
                }
            }
        }
    }
    $script:pcPrev = @{ Time = $now; Procs = $sample }
    $top = @($procs | Sort-Object cpu -Descending | Select-Object -First 8)
    $coachProcs = @($procs | Where-Object { $_.coach } | Sort-Object cpu -Descending)
    $gpu = Get-GpuHealth
    $cpuTemp = $(if ($win) { Get-CpuTemperature } else { [pscustomobject]@{ available = $false; reason = "Read on Windows only." } })
    # The last 10 samples (about 5 minutes), so the page can tell a spike from
    # a PC that stays near 100%.
    $script:pcHistory = @(@($script:pcHistory) + [pscustomobject]@{
        t = $now.ToString("yyyy-MM-ddTHH:mm:ss", [Globalization.CultureInfo]::InvariantCulture)
        cpu = $(if ($cpu.available) { $cpu.total } else { $null })
        gpu = $(if ($gpu.available) { $gpu.util } else { $null })
        gpuTemp = $(if ($gpu.available) { $gpu.temp } else { $null })
        cpuTemp = $(if ($cpuTemp.available) { $cpuTemp.celsius } else { $null })
    } | Select-Object -Last 10)
    return [pscustomobject]@{
        cpu = [pscustomobject]$cpu; cpuTemp = $cpuTemp; gpu = $gpu; ram = $ram; disks = $disks
        top = $top; coach = $coachProcs; history = $script:pcHistory
        perProgramNote = $(if ($procs.Count) { "" } else { "CPU per program shows from the second reading (30 s)." })
    }
}
