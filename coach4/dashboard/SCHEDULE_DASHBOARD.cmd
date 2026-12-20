@echo off
rem Starts the Coach dashboard updater (hidden) every time you sign in to
rem Windows, by putting a small launcher in your Startup folder. No admin
rem rights needed. To undo: run this file again with the word remove, or
rem delete "Coach dashboard updater.cmd" from the Startup folder.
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
>> "%LAUNCHER%" echo start "Coach dashboard updater" /min powershell -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "%~dp0update_dashboard.ps1" -Repo "%REPO%"
echo Wrote "%LAUNCHER%".
echo From your next sign-in the updater starts by itself; open %~dp0dashboard.html to look.
endlocal
