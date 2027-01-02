@echo off
rem Coach live dashboard: writes data.js once, starts the updater and the
rem control helper (each in a minimized window), then opens the dashboard at
rem http://127.0.0.1:8765 (this PC only), where the self-play buttons work.
rem The updater only reads Coach's files; the control helper only starts and
rem stops self-play. Neither starts, stops or changes a match, tune or training.
rem Older copies of either are stopped first, so only one of each runs.
rem Optional: the Coach folder to read as the first argument. Without it,
rem G:\coach4 if it exists, otherwise the repository this file is in.
setlocal
set "REPO=%~1"
if "%REPO%"=="" if exist "G:\coach4\coach4\pack" set "REPO=G:\coach4"
if "%REPO%"=="" for %%I in ("%~dp0..\..") do set "REPO=%%~fI"
set "DATA=G:\nnue-data"
set "DATAGEN=G:\coach4-datagen"
echo Reading Coach files in %REPO%; self-play from %DATAGEN%, data in %DATA%
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0update_dashboard.ps1" -Repo "%REPO%" -Data "%DATA%" -StatusBranch codex/coach4-dashboard-lc0 -Once -FetchMinutes 0 -StopOthers
start "Coach dashboard updater" /min powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0update_dashboard.ps1" -Repo "%REPO%" -Data "%DATA%" -StatusBranch codex/coach4-dashboard-lc0
start "Coach dashboard control" /min powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0control_server.ps1" -Repo "%REPO%" -Data "%DATA%" -DatagenRepo "%DATAGEN%" -Branch codex/coach4-dashboard-lc0 -StopOthers
timeout /t 3 /nobreak >nul
start "" "http://127.0.0.1:8765/"
endlocal
