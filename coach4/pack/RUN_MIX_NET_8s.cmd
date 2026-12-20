@echo off
cd /d "%~dp0..\.."
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_mix_test.ps1" -Match %*
exit /b %ERRORLEVEL%
