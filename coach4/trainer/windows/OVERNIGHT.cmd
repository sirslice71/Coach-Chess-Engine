@echo off
rem Coach 4.0 overnight queue: double-click to start. It trains every net in
rem queue.txt, checks it, and plays it against the best net so far, with no
rem questions. Results: OVERNIGHT-RESULTS.txt next to this file.
rem   OVERNIGHT.cmd check   only checks the setup and builds, then stops.
cd /d "%~dp0"
if /i "%~1"=="check" (
  powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0overnight.ps1" -Check
) else (
  powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0overnight.ps1"
)
if errorlevel 1 (echo. & echo The overnight queue stopped with an error; see the lines above. & pause)
