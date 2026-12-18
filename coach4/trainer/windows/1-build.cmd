@echo off
rem Builds the trainer with CUDA. The first build downloads bullet and takes a few minutes.
setlocal
cd /d "%~dp0.."
cargo build --release --features cuda
if errorlevel 1 (echo BUILD FAILED & exit /b 1)
echo Built target\release\coach4-trainer.exe
endlocal
