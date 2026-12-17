@echo off
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_pack.ps1" -TC 10+0.1 -CandidateName coach3-ks -CandidateOption KingSafety=true -BaselineName coach3 -BaselineOption KingSafety=false -Tag ks_vs_corrhist %*
pause
