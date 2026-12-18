@echo off
rem Starts OVERNIGHT.cmd at a set time, once. Usage: SCHEDULE_OVERNIGHT.cmd 23:00
rem The PC must be on and you must be signed in at that time.
rem To cancel: schtasks /Delete /TN "Coach overnight" /F
if "%~1"=="" (echo Give a start time, for example: SCHEDULE_OVERNIGHT.cmd 23:00 & exit /b 1)
schtasks /Create /TN "Coach overnight" /TR "\"%~dp0OVERNIGHT.cmd\"" /SC ONCE /ST %~1 /F
