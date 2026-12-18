@echo off
rem Usage: 6-check-net.cmd checkpoints\coach4-768x256-40
rem Prints bullet's own score and Coach's score for the same positions.
rem Coach uses the rounded integer file, bullet the float weights, so they can
rem differ by rounding; 8-quant-report.cmd shows how much.
setlocal
if "%~1"=="" (echo Give a checkpoint folder, for example: 6-check-net.cmd checkpoints\coach4-768x256-40 & exit /b 1)
cd /d "%~dp0.."
set "CKPT=%~f1"
echo == bullet (float, side to move, cp)
target\release\coach4-trainer.exe eval "%CKPT%" windows\check-fens.txt
echo == Coach (integer, side to move, cp; two columns: incremental and from scratch)
pushd ..\..\coach3
cargo build --release --bin coach4-nnue-check --features coach3-corrhist,coach4-nnue
if errorlevel 1 (popd & echo BUILD FAILED & exit /b 1)
target\release\coach4-nnue-check.exe "%CKPT%\quantised.bin" "%~dp0check-fens.txt" --plies 0
popd
endlocal
