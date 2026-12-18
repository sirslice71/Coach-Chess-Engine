@echo off
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_g32_pack.ps1" -TC 10+0.1 -Concurrency 18
pause
