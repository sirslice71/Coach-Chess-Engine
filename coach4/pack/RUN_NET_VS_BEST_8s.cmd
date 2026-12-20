@echo off
rem Drag the new net (quantised.bin) onto this file, or run: RUN_NET_VS_BEST_8s.cmd C:\path\quantised.bin
rem Plays it against the best net so far (BEST_NET.txt; asked the first time) at 8+0.1, at most 4,000 games.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_net_vs_net.ps1" -New "%~1" -TC 8+0.1
pause
