@echo off
cd /d "%~dp0..\.."
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0relabel_latest.ps1" %*
exit /b %ERRORLEVEL%
