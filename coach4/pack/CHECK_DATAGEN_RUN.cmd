@echo off
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0check_datagen_run.ps1" %*
exit /b %ERRORLEVEL%
