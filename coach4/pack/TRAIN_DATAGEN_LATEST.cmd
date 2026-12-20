@echo off
cd /d "%~dp0..\.."
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0datagen_tasks.ps1" -Task TrainLatest %*
exit /b %ERRORLEVEL%
