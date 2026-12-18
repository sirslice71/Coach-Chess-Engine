@echo off
rem Usage: 5-resume.cmd 20   (carries on after checkpoints\NET_ID-20)
setlocal
call "%~dp0settings.cmd"
if "%~1"=="" (echo Give the last saved superbatch, for example: 5-resume.cmd 20 & exit /b 1)
set /a NEXT=%~1+1
cd /d "%~dp0.."
target\release\coach4-trainer.exe train "%DATA%" --id %NET_ID% --superbatches %SUPERBATCHES% --threads %THREADS% --hidden %HIDDEN% --qb %QB% --l1-clip %L1CLIP% --out checkpoints --resume checkpoints\%NET_ID%-%~1 --start %NEXT%
endlocal
