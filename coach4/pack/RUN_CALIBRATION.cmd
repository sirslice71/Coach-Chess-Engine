@echo off
rem Coach with its best net against the rated engines in engines.txt at 10+0.1.
rem Put the engines in coach4\engines first. No questions; run again to resume.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_calibration.ps1" -TC 10+0.1
pause
