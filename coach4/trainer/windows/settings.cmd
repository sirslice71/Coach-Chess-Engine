@echo off
rem Coach 4.0 NNUE training settings. Edit DATA if your file has another name.
set "DATA=G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack"
rem CPU threads that read the data file (your GPU waits if this is too low).
set "THREADS=6"
rem Full run length: 40 superbatches of about 100 million positions each.
set "SUPERBATCHES=40"
rem Net shape. The first net was HIDDEN=256, QB=64, L1CLIP=1.98.
rem The next candidate: 512 wide, output layer rounded twice as finely
rem (QB 128) and clipped to 0.99, so Coach keeps its fast output code.
rem For 256 wide with the finer rounding, set HIDDEN=256 only.
rem A resumed run must keep the values it started with.
set "HIDDEN=512"
set "QB=128"
set "L1CLIP=0.99"
set "NET_ID=coach4-768x%HIDDEN%-q%QB%"
