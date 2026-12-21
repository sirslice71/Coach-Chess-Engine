@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_search_option_sprt.ps1" %*
exit /b %errorlevel%
