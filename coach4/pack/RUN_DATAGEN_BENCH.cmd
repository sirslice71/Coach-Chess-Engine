@echo off
rem Disagreement weighting defaults on at 10 percentage points; pass -NoWeight to disable.
cd /d "%~dp0..\.."
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_datagen.ps1" -Bench 5 -Threads 18 %*
pause
