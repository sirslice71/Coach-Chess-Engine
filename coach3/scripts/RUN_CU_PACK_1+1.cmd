@echo off
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_pack.ps1" -TC 60+1 -CandidateName coach3-cu -CandidateOption ClockUse=true -BaselineName coach3 -BaselineOption ClockUse=false -Tag cu_vs_corrhist %*
pause
