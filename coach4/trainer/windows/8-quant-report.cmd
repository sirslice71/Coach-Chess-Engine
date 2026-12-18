@echo off
rem Usage: 8-quant-report.cmd checkpoints\coach4-768x256-40
rem Shows where the gap between bullet's float score and Coach's integer
rem score comes from: rounding of the first layer, rounding of the output
rem layer, or a mismatch. Reads raw.bin and quantised.bin in the checkpoint.
setlocal
if "%~1"=="" (echo Give a checkpoint folder, for example: 8-quant-report.cmd checkpoints\coach4-768x256-40 & exit /b 1)
cd /d "%~dp0.."
set "CKPT=%~f1"
pushd ..\..\coach3
cargo build --release --bin coach4-nnue-quant --features coach3-corrhist,coach4-nnue
if errorlevel 1 (popd & echo BUILD FAILED & exit /b 1)
target\release\coach4-nnue-quant.exe "%CKPT%" "%~dp0check-fens.txt"
popd
endlocal
