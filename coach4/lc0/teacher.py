"""Lc0 v0.32.1 classic search. Keep one byte pipe per independent worker."""
import concurrent.futures
import contextlib
import queue
import re
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT/"pack"), str(ROOT/"datagen")]
from uci_probe import HANDSHAKE
from scale_statistics import leela_cp
from label_transforms import cap_value

ENGINE = "e32164ceb85ab128e6fe5e02d34cf17608d638335ae7d519f82a58c372e9666b"
NET = "baa560022c7bd3407d56915bfdf2c9c671175688a6e16b1a14471dbe6b3cdbfd"
WEIGHTS = "t3-512x15x16h-distill2-swa-03477500.pb.gz"
OPTIONS = dict(Threads=1, TaskWorkers=0, MinibatchSize=8, NNCacheSize=1024,
               ContemptMode="disable", Contempt=0, DrawScore=0, WDLCalibrationElo=0,
               SmartPruningFactor=0, VerboseMoveStats="true", ScoreType="Q",
               UCI_Chess960="true")
# v0.32.1 src/search/classic/search.cc GetVerboseStats prints five decimals.
# The node line already negates the parent perspective. Children are STM too.
STAT = re.compile(r"^info string\s+(\S+)\s+.*?\bN:\s*(\d+).*?\(Q:\s*([+-]?\d\.\d{5})\)")


def label(q_white):
    if not -1 <= q_white <= 1:
        raise ValueError("Invalid Q")
    return cap_value(leela_cp(q_white), 2500)


def parse(lines, side, nodes):
    move = lines[-1].split()[1]
    stats = {m[1]: (int(m[2]), float(m[3])) for line in lines if (m := STAT.match(line))}
    if side not in ("w", "b") or "node" not in stats or stats["node"][0] < 1:
        raise ValueError(f"Missing root Q or invalid side: {lines[-4:]}")
    # Match GetBestEval. Never take an unvisited child's first-play urgency.
    if nodes == 1:
        q = stats["node"][1]
    elif move in stats and stats[move][0]:
        q = stats[move][1]
    else:
        raise ValueError(f"Missing visited bestmove Q for {move}: {lines[-4:]}")
    if not -1 <= q <= 1:
        raise ValueError("Out-of-range Q")
    return q if side == "w" else -q


class Teacher:
    def __init__(self, command, weights, backend, batch=8):
        self.process = subprocess.Popen(command, cwd=Path(command[0]).resolve().parent,
                                        stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.STDOUT)
        self.messages = queue.Queue()
        self.reader = threading.Thread(target=self.read, daemon=True)
        self.reader.start()
        try:
            header = self.request(HANDSHAKE, "uciok")
            if "id name Lc0 v0.32.1" not in header:
                raise ValueError(f"Unexpected lc0 build: {header[:6]}")
            opts = dict(WeightsFile=str(weights), Backend=backend, **OPTIONS)
            opts["MinibatchSize"] = batch
            for name in opts:
                if not any(line.startswith(f"option name {name} type ") for line in header):
                    raise ValueError("Missing lc0 option "+name)
            settings = "".join(f"setoption name {k} value {v}\n" for k,v in opts.items())
            self.request((settings+"isready\n").encode("utf-8"), "readyok")
        except BaseException:
            self.close()
            raise

    def read(self):
        try:
            for line in self.process.stdout:
                self.messages.put(line.decode("utf-8","replace").strip())
        finally:
            self.messages.put(None)

    def request(self, payload, end):
        self.process.stdin.write(payload)
        self.process.stdin.flush()
        deadline = time.monotonic()+120
        lines = []
        while True:
            try:
                line = self.messages.get(timeout=max(0, deadline-time.monotonic()))
            except queue.Empty:
                raise TimeoutError(f"lc0 timeout waiting for {end}: {lines[-6:]}")
            if line and ("out of memory" in line.lower() or "alloc_failed" in line.lower()):
                raise RuntimeError(f"GPU memory allocation failed: {line}")
            if line is None or line.lower().startswith(("error","unknown command","unknown option")):
                raise RuntimeError(f"lc0 failed before {end}: {lines[-6:]} {line}")
            lines.append(line)
            if line.startswith(end):
                return lines

    def score(self, fen, nodes):
        if len(fen.split()) != 6 or len(fen.splitlines()) != 1 or nodes not in (1,25,50,100):
            raise ValueError("Invalid position or node budget")
        payload = f"ucinewgame\nposition fen {fen}\ngo nodes {nodes}\n".encode("ascii")
        return parse(self.request(payload, "bestmove "), fen.split()[1], nodes)

    def close(self):
        p = self.process
        try:
            p.stdin.write(b"quit\n")
            p.stdin.flush()
            p.wait(timeout=5)
        except (OSError,subprocess.TimeoutExpired):
            p.kill()
            p.wait()
        finally:
            self.reader.join(timeout=5)
            p.stdin.close()
            p.stdout.close()


@contextlib.contextmanager
def team(command, weights, workers, backend="cuda-fp16", batch=8):
    with contextlib.ExitStack() as stack:
        engines = []
        for _ in range(workers):
            engine = Teacher(command, weights, backend, batch)
            stack.callback(engine.close)
            engines.append(engine)
        executor = stack.enter_context(concurrent.futures.ThreadPoolExecutor(workers))

        def score(fens, nodes):
            result = [None]*len(fens)
            def stripe(i):
                for j in range(i,len(fens),workers):
                    result[j] = engines[i].score(fens[j],nodes)
            list(executor.map(stripe,range(workers)))
            return result
        yield score
