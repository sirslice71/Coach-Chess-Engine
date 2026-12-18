@echo off
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_pack.ps1" -TC 60+0.6 -CandidateExe coach3-half-v3.exe -CandidateName coach3-np-half -CandidateOption none -BaselineExe coach3-pawn-v3.exe -BaselineName coach3-pawn -BaselineOption none -Tag nphalf_vs_pawn %*
pause
