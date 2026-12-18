@echo off
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_mateguard_pack.ps1" -TC 10+0.1 -Concurrency 4
pause
