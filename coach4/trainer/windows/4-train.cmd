@echo off
rem Full run. Saves a checkpoint every 10 superbatches in checkpoints\NET_ID-N\
rem (quantised.bin in each is the file Coach loads). Safe to stop with Ctrl+C;
rem 5-resume.cmd carries on from the last checkpoint.
setlocal
call "%~dp0settings.cmd"
cd /d "%~dp0.."
target\release\coach4-trainer.exe train "%DATA%" --id %NET_ID% --superbatches %SUPERBATCHES% --threads %THREADS% --hidden %HIDDEN% --qb %QB% --l1-clip %L1CLIP% --out checkpoints
endlocal
