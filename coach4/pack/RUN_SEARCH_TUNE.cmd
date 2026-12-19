@echo off
rem Coach 4.0 search re-tune: about 10 hours at 18 games at once. Ctrl+C is safe;
rem run again to carry on. It waits while a match or training is running.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_search_tune.ps1"
pause
