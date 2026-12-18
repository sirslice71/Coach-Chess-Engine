@echo off
rem Drag the new net (quantised.bin) onto this file, or run: RUN_NET_VS_BEST_60s.cmd C:\path\quantised.bin
rem Plays it against the best net so far (BEST_NET.txt; asked the first time).
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_net_vs_net.ps1" -New "%~1" -TC 60+0.6
pause
