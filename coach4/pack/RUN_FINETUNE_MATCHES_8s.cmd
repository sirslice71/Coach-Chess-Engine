@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_finetune_matches.ps1" %*
exit /b %errorlevel%
