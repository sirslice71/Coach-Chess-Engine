@echo off
rem One superbatch (about 100 million positions). Shows positions per second,
rem so you can work out how long the full run takes. Output: checkpoints-smoke\
setlocal
call "%~dp0settings.cmd"
cd /d "%~dp0.."
target\release\coach4-trainer.exe train "%DATA%" --id smoke --superbatches 1 --threads %THREADS% --hidden %HIDDEN% --qb %QB% --l1-clip %L1CLIP% --out checkpoints-smoke
endlocal
