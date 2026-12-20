<#
Sends Ctrl+C to the console that a process runs in (the "Coach self-play"
window), exactly as if Ctrl+C were pressed there: Codex's generator then
stops new games, finishes the ones in progress and marks the run COMPLETE.
Run it as its own hidden process; it detaches from its own console first.
#>
param([Parameter(Mandatory = $true)][int]$TargetPid)
Add-Type -Namespace CoachDash -Name Con -MemberDefinition @'
[DllImport("kernel32.dll", SetLastError = true)] public static extern bool FreeConsole();
[DllImport("kernel32.dll", SetLastError = true)] public static extern bool AttachConsole(uint processId);
[DllImport("kernel32.dll", SetLastError = true)] public static extern bool SetConsoleCtrlHandler(System.IntPtr handler, bool add);
[DllImport("kernel32.dll", SetLastError = true)] public static extern bool GenerateConsoleCtrlEvent(uint ctrlEvent, uint processGroupId);
'@
[CoachDash.Con]::FreeConsole() | Out-Null
if (-not [CoachDash.Con]::AttachConsole([uint32]$TargetPid)) { exit 2 }
# This helper ignores the Ctrl+C it sends to the console it just joined.
[CoachDash.Con]::SetConsoleCtrlHandler([IntPtr]::Zero, $true) | Out-Null
$sent = [CoachDash.Con]::GenerateConsoleCtrlEvent(0, 0)
Start-Sleep -Milliseconds 500
[CoachDash.Con]::FreeConsole() | Out-Null
if ($sent) { exit 0 } else { exit 3 }
