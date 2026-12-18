@echo off
rem Usage: 7-build-coach-with-net.cmd checkpoints\coach4-768x256-40
rem Builds coach2-uci.exe with the net built in (EvalFile default <embedded>),
rem copied to coach4-nnue-engine.exe next to this script. Turn the net off in a
rem GUI with: setoption name EvalFile value none
setlocal
if "%~1"=="" (echo Give a checkpoint folder & exit /b 1)
set "COACH4_EVALFILE=%~f1\quantised.bin"
if not exist "%COACH4_EVALFILE%" (echo MISSING: %COACH4_EVALFILE% & exit /b 1)
pushd "%~dp0..\..\..\coach3"
cargo build --release --bin coach2-uci --features coach3-corrhist,coach4-nnue-embed
if errorlevel 1 (popd & echo BUILD FAILED & exit /b 1)
copy /y target\release\coach2-uci.exe "%~dp0coach4-nnue-engine.exe" >nul
popd
echo Built %~dp0coach4-nnue-engine.exe
endlocal
