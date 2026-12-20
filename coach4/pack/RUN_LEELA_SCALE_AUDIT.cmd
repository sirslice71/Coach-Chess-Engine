@echo off
cd /d "%~dp0..\.."
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_leela_scale_audit.ps1" %*
exit /b %ERRORLEVEL%
