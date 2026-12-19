@echo off
rem Coach 4.0 with ClockLeadExtension on against off, same net, at 60+0.6: up to 1,500 games, SPRT 0 to 10.
rem Run from the coach4/clock-lead branch. No questions; run again to resume.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_clocklead_pack.ps1" -TC 60+0.6
pause
