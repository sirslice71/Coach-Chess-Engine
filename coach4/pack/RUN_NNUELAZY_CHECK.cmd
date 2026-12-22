@echo off
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_nnuelazy_check.ps1" %*
exit /b %errorlevel%
