@echo off
rem Coach 4.0 NNUE training settings. Edit DATA if your file has another name.
set "DATA=G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack"
rem CPU threads that read the data file (your GPU waits if this is too low).
set "THREADS=6"
rem Full run length: 40 superbatches of about 100 million positions each.
set "SUPERBATCHES=40"
set "NET_ID=coach4-768x256"
