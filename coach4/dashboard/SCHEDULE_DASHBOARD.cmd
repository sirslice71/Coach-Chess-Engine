@echo off
rem Starts the Coach dashboard updater and control helper (hidden) every time
rem you sign in to Windows, by putting a small launcher in your Startup
rem folder. No admin rights needed. To undo: run this file again with the word
rem remove, or delete "Coach dashboard updater.cmd" from the Startup folder.
setlocal
set "STARTUP=%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup"
set "LAUNCHER=%STARTUP%\Coach dashboard updater.cmd"
if /i "%~1"=="remove" (
  del "%LAUNCHER%" 2>nul
  echo Removed "%LAUNCHER%".
  goto :eof
)
set "REPO=%~1"
if "%REPO%"=="" if exist "G:\coach4\coach4\pack" set "REPO=G:\coach4"
if "%REPO%"=="" for %%I in ("%~dp0..\..") do set "REPO=%%~fI"
> "%LAUNCHER%" echo @echo off
>> "%LAUNCHER%" echo start "Coach dashboard updater" /min powershell -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "%~dp0update_dashboard.ps1" -Repo "%REPO%" -Data "G:\nnue-data"
>> "%LAUNCHER%" echo start "Coach dashboard control" /min powershell -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "%~dp0control_server.ps1" -Repo "%REPO%" -Data "G:\nnue-data" -DatagenRepo "G:\coach4-datagen"
echo Wrote "%LAUNCHER%".
echo From your next sign-in both start by themselves; open http://127.0.0.1:8765/ to look.
endlocal
