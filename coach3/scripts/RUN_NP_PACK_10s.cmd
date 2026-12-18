@echo off
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_pack.ps1" -TC 10+0.1 -CandidateName coach3-np -CandidateOption NonPawnCorrHist=true -BaselineName coach3 -BaselineOption NonPawnCorrHist=false -Tag np_vs_corrhist %*
pause
