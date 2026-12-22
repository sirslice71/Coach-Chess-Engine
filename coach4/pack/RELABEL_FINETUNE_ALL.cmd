@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0relabel_finetune_all.ps1" %*
exit /b %errorlevel%
