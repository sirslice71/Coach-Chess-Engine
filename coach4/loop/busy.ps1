# Run out of process so the supervisor can publish status while waiting.
$ErrorActionPreference = 'Stop'
try {
    $jobs = 'deep_rescore|net_drift|label_conflicts|run_finetune|relabel|run_datagen|run_search|run_history_sprt|night_train|night_finetune|make_release|build_pgo|run_(pack|nnue_pack|net_vs_net|calibration|tune_check|search_tune|loss_mining|mix_test|clocklead)|overnight\.ps1'
    $names = 'fastchess','cutechess-cli','cargo','rustc','coach4-trainer','coach4-datagen','trainer','datagen','coach4-spsa','loss_miner','stockfish*'
    if (Get-Process -Name $names -ErrorAction SilentlyContinue) { exit 1 }
    if (Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and $_.CommandLine -match $jobs }) { exit 1 }
    exit 0
} catch {
    Write-Warning $_
    exit 2
}
