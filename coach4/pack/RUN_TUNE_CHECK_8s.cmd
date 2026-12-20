@echo off
rem Tuned search settings against today's, same engine and net, at 8+0.1, up to 4,000 games.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_tune_check.ps1" -TC 8+0.1
pause
