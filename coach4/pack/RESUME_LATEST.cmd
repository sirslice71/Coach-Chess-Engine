@echo off
cd /d "%~dp0..\.."
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_datagen.ps1" -ResumeLatest %*
exit /b %ERRORLEVEL%
