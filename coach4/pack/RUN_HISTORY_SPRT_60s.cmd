@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_history_sprt.ps1" -Slow %*
exit /b %errorlevel%
