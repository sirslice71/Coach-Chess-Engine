@echo off
rem Usage: 7-build-coach-with-net.cmd <checkpoint folder>, for example
rem   7-build-coach-with-net.cmd G:\coach4\coach4\trainer\checkpoints\q1024-w30-sb80-80
rem Builds coach2-uci.exe with the net built in (EvalFile default <embedded>),
rem copied to coach4-nnue-engine.exe next to this script. Turn the net off in a
rem GUI with: setoption name EvalFile value none
setlocal
if "%~1"=="" (echo Give a checkpoint folder & exit /b 1)
set "COACH4_EVALFILE=%~f1\quantised.bin"
if not exist "%COACH4_EVALFILE%" (echo MISSING: %COACH4_EVALFILE% & exit /b 1)
rem Its own build folder (coach3\target\embed), so it never touches the exe
rem that the overnight queue or a pack is using. x86-64-v3 (AVX2), like the
rem match builds; king safety is used only with EvalFile none.
set "RUSTFLAGS=-C target-cpu=x86-64-v3"
pushd "%~dp0..\..\..\coach3"
cargo build --release --bin coach2-uci --features coach3-corrhist,coach4-nnue-embed,coach3-king-safety --target-dir target\embed
if errorlevel 1 (popd & echo BUILD FAILED & exit /b 1)
copy /y target\embed\release\coach2-uci.exe "%~dp0coach4-nnue-engine.exe" >nul
popd
echo Built %~dp0coach4-nnue-engine.exe
endlocal
