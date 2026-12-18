@echo off
rem Drag the net (quantised.bin) onto this file to play it against Coach 3.1.0.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_nnue_pack.ps1" -Net "%~1" -TC 10+0.1 -BaseTag v3.1.0
pause
