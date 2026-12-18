@echo off
rem Reads the first 50 million positions and reports how many pass the filter.
rem CPU only. Run it once to confirm the file is a readable binpack.
setlocal
call "%~dp0settings.cmd"
cd /d "%~dp0.."
target\release\coach4-trainer.exe count "%DATA%" --limit 50000000
endlocal
