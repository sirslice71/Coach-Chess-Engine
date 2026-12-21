@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0relabel_finetune_latest.ps1" %*
exit /b %errorlevel%
