@echo off
rem Tuned search settings against today's, same engine and net, at 60+0.6.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_tune_check.ps1" -TC 60+0.6
pause
