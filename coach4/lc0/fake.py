"""Synthetic UCI fixture. No chess engine or weights."""
import sys
assert sys.stdin.buffer.readline()==b"uci\n"
print("id name Lc0 v0.32.1")
for key in ("WeightsFile Backend Threads TaskWorkers MinibatchSize NNCacheSize ContemptMode "
            "Contempt DrawScore WDLCalibrationElo SmartPruningFactor VerboseMoveStats ScoreType UCI_Chess960").split():
    if key == "Backend":
        print("option name Backend type combo default cuda-auto var cuda-auto var cuda-fp16 var cuda var trivial")
    else:
        print("option name", key, "type string default unused")
print("uciok",flush=True)
options={}
for raw in sys.stdin.buffer:
    line=raw.decode().strip()
    if line.startswith("setoption "):
        key, value = line[15:].split(" value ")
        options[key]=value
    elif line=="isready":
        assert options["ContemptMode"]=="disable" and options["Contempt"]=="0"
        assert options["DrawScore"]=="0" and options["VerboseMoveStats"]=="true"
        assert options["ScoreType"]=="Q" and options["SmartPruningFactor"]=="0"
        if options["Backend"] == "cuda" and options["MinibatchSize"] == "64":
            print("CUDA out of memory",flush=True)
            continue
        print("readyok",flush=True)
        state="ready"
    elif line=="ucinewgame":
        state="new"
    elif line.startswith("position fen "):
        assert state=="new"
        state="position"
    elif line=="quit":
        break
    else:
        assert state=="position" and line in ("go nodes 100","go nodes 1","go nodes 25","go nodes 50")
        state="ready"
        print("info depth 2 score cp 9999 wdl 1000 0 0")
        print("info string d2d4 (   3) N:      12 (+ 0) (Q: -0.55555)")
        print("info string e2e4 (   4) N:      87 (+ 0) (Q:  0.12345)")
        print("info string node  (  20) N:     100 (+ 0) (Q: -0.23456)")
        print("bestmove e2e4",flush=True)
