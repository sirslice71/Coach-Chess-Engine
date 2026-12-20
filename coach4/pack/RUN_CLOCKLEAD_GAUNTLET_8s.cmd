@echo off
rem Clock-lead on and off each play the same opponents (Jackknife-2.0.0, Mantissa, Bit-Genie) at 8+0.1, about 4,000 games each, then compares them.
rem Run from the coach4/clock-lead worktree. It waits if another match, tune or self-play is running. Run again to resume.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_clocklead_gauntlet.ps1" -TC 8+0.1
pause
