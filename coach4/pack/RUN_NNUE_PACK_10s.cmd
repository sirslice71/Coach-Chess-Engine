@echo off
rem Drag the net (quantised.bin) onto this file, or run: RUN_NNUE_PACK_10s.cmd C:\path\quantised.bin
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_nnue_pack.ps1" -Net "%~1" -TC 10+0.1
pause
