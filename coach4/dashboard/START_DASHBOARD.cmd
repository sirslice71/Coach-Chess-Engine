@echo off
rem Coach live dashboard: writes data.js once, opens dashboard.html, then keeps
rem the updater running in a minimized window (close that window to stop it).
rem It only reads Coach's files; it never starts, stops or changes a run.
rem An older dashboard updater still running is stopped first, so only one writes.
rem Optional: the Coach folder to read as the first argument. Without it,
rem G:\coach4 if it exists, otherwise the repository this file is in.
setlocal
set "REPO=%~1"
if "%REPO%"=="" if exist "G:\coach4\coach4\pack" set "REPO=G:\coach4"
if "%REPO%"=="" for %%I in ("%~dp0..\..") do set "REPO=%%~fI"
echo Reading Coach files in %REPO%
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0update_dashboard.ps1" -Repo "%REPO%" -Once -FetchMinutes 0 -StopOthers
start "" "%~dp0dashboard.html"
start "Coach dashboard updater" /min powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0update_dashboard.ps1" -Repo "%REPO%"
endlocal
