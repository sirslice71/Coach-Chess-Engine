"""Compare the frozen search37 and RC57 jobs with the 4.0.1 release net and HCE."""
import csv
import hashlib
import json
import re
import subprocess
from pathlib import Path

import chess

EXE_SHA = "a059191cfae8aa620d6a67ed48c4efc53f879fd97fab58ba2e42d4f098fcbfaf"
NET_SHA = "686199f23f5de6490d458025450365f6c36361c509a07f276e8e6f25369f8f69"


def extract():
    data = Path("Coach-4.0.1.exe").read_bytes()
    assert hashlib.sha256(data).hexdigest() == EXE_SHA
    weights = (771 * 2048 + 1) * 2
    size = (weights + 10 + 63) // 64 * 64
    found = []
    for match in re.finditer(b"CoachQB=\x80\x00", data):
        start = match.start() - weights
        net = data[start:start + size]
        if hashlib.sha256(net).hexdigest() == NET_SHA:
            found.append(net)
    assert len(found) == 1
    path = Path("release-net.bin").resolve()
    path.write_bytes(found[0])
    return path


def cases():
    jobs = []
    with Path("base/coach3/reference-inputs/coach2-search-jobs.tsv").open() as f:
        for name, fen, moves, depth in csv.reader(f, delimiter="\t", quoting=csv.QUOTE_NONE):
            pos = "startpos" if fen == "startpos" else "fen " + fen
            jobs.append((name, pos + (" moves " + moves if moves else ""), depth))
    assert len(jobs) == 37
    rc = [(name, pos, "10") for name, pos, _ in jobs]
    for item in json.loads(Path("sts.json").read_text())["positions"]:
        board, ops = chess.Board.from_epd(item["epd"])
        rc.append((ops["id"], "fen " + board.fen(), "10"))
    assert len(rc) == 57
    return jobs + rc


def search(binary, net, lazy, jobs):
    with subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
        def command(text, end):
            print(text, file=p.stdin, flush=True)
            lines = []
            for line in p.stdout:
                lines.append(line.rstrip())
                if line.startswith(end):
                    return lines
            raise RuntimeError((text, lines))

        try:
            header = command("uci", "uciok")
            options = ["Hash value 16", "OpeningVariety value false", f"EvalFile value {net}"]
            if lazy is not None:
                assert "option name NNUELazy type check default true" in header
                options.insert(0, f"NNUELazy value {lazy}")
            reply = command("".join(f"setoption name {o}\n" for o in options) + "isready", "readyok")
            expected = "EvalFile off:" if net == "none" else "loaded: (768 -> 2048)"
            assert any(expected in line for line in reply), reply
            assert not any("rejected" in line for line in reply), reply
            answers = []
            for name, pos, depth in jobs:
                command(f"ucinewgame\nposition {pos}\nisready", "readyok")
                lines = command(f"go depth {depth}", "bestmove ")
                info = next(line for line in reversed(lines) if line.startswith("info depth "))
                # Ignore only timing fields. Keep score type, bounds and the complete PV.
                info = re.sub(r" (?:time|nps) \d+", "", info)
                assert " score " in info and " nodes " in info
                answers.append((name, lines[-1], info))
            return answers
        finally:
            print("quit", file=p.stdin, flush=True)


if __name__ == "__main__":
    jobs = cases()
    for net in ("none", extract()):
        reference = search("./base-uci", net, None, jobs)
        for lazy in ("false", "true"):
            actual = search("./speed-uci", net, lazy, jobs)
            for old, new in zip(reference, actual, strict=True):
                assert old == new, (old, new)
            print(net, lazy, "search37 and RC57 matched", flush=True)
