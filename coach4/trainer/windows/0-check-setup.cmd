@echo off
rem Checks that everything the trainer needs is installed. Changes nothing.
setlocal
call "%~dp0settings.cmd"
set FAIL=0
echo == Rust
where cargo >nul 2>nul && (cargo --version & rustc --version) || (echo MISSING: Rust. Install from https://rustup.rs & set FAIL=1)
echo == NVIDIA driver
where nvidia-smi >nul 2>nul && nvidia-smi --query-gpu=name,driver_version,memory.total --format=csv,noheader || (echo MISSING: nvidia-smi & set FAIL=1)
echo == CUDA Toolkit
if defined CUDA_PATH (echo CUDA_PATH=%CUDA_PATH%) else (echo MISSING: CUDA_PATH is not set. Install the CUDA Toolkit, then open a new window. & set FAIL=1)
if defined CUDA_PATH if not exist "%CUDA_PATH%\lib\x64\cublas.lib" (echo MISSING: %CUDA_PATH%\lib\x64\cublas.lib & set FAIL=1)
where nvcc >nul 2>nul && nvcc --version | findstr release
echo == Training data
if exist "%DATA%" (for %%F in ("%DATA%") do echo %%~nxF  %%~zF bytes) else (echo MISSING: %DATA%  Edit settings.cmd if the name differs. & set FAIL=1)
echo.
if %FAIL%==0 (echo All set.) else (echo Fix the MISSING lines above, then run this again.)
endlocal
