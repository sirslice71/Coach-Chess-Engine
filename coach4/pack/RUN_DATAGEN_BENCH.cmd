@echo off
cd /d "%~dp0..\.."
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_datagen.ps1" -Bench 5 -Threads 18 %*
pause
