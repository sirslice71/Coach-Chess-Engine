"""No games. Fixed-depth checks that the king-safety merge changes nothing it
should not:

1. fallback: with no net, the merged engine (king safety on by default) gives
   the same search output as the released 3.1.0 source (8be187e).
2. nnue: with a net loaded, the merged engine gives the same output as the
   coach4/nnue source it was merged from, for every net listed below.
3. nnue-ks-off: with a net loaded, KingSafety off gives the same output as on.

Output compared: bestmove, and score, nodes and PV at every iteration.
Positions: the 37 native-depth search jobs, then those 37 plus 20 STS
positions at depth 10 (RC57).

Nets: the repository's hand-made test net on both packs; two random nets
with roughly a trained net's weight sizes (one 256 wide at QB 64, one 512
wide at QB 128) on the 37 native-depth jobs only, because random nets make
depth-10 searches very slow (about 13 seconds a position); and any trained
nets named in the COACH4_EXTRA_NETS environment variable (paths separated by
the system's path separator) on both packs.
"""
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path.cwd()
OUT = ROOT / "ks-merge-results"
OUT.mkdir(exist_ok=True)
BASE = os.environ.get("COACH4_NNUE_BASE", "55e345a64e5a71c7afec3404f0af2d9ab4700556")


def build(folder, features, label):
    target = OUT / ("target-" + label)
    subprocess.run(["cargo", "build", "--release", "--locked", "--bin", "coach2-uci", "--no-default-features",
                    "--features", features, "--target-dir", str(target.resolve())], cwd=folder, check=True)
    return target / "release" / "coach2-uci"


def responses(exe, cases, net=None, extra=()):
    lines = ["uci", "setoption name Hash value 16", "setoption name OpeningVariety value false", *extra]
    if net:
        lines.append("setoption name EvalFile value " + str(net.resolve()))
    for _ident, fen, moves, depth in cases:
        lines += ["ucinewgame",
                  "position " + ("startpos" if fen == "startpos" else "fen " + fen) + (" moves " + moves if moves else ""),
                  "go depth " + depth]
    out = subprocess.check_output([str(exe.resolve())], input=("\n".join(lines + ["quit"]) + "\n").encode(),
                                  timeout=3600).decode()
    if net:
        assert "loaded:" in out, "Net not loaded: " + str(net)
    groups, infos = [], []
    for line in out.splitlines():
        if line.startswith("info depth "):
            infos.append({k: re.search(p, line).group(1) for k, p in [
                ("depth", r"depth (\d+)"), ("score", r"score (cp -?\d+|mate -?\d+)"),
                ("nodes", r"nodes (\d+)"), ("pv", r"pv (.*)")]})
        if line.startswith("bestmove "):
            groups.append({"bestmove": line.split()[1], "iterations": infos})
            infos = []
    assert len(groups) == len(cases), (len(groups), len(cases))
    return groups, out


def compare(label, rows, left, right, net=None, left_extra=(), right_extra=()):
    a, raw_a = responses(left, rows, net, left_extra)
    b, raw_b = responses(right, rows, net, right_extra)
    (OUT / (label + "-before.log")).write_text(raw_a)
    (OUT / (label + "-after.log")).write_text(raw_b)
    differences = [{"id": row[0], "before": x, "after": y} for row, x, y in zip(rows, a, b) if x != y]
    print(f"{label}: {len(rows)} positions, {len(differences)} different", flush=True)
    return {"check": label, "rows": len(rows), "differences": differences}


def main():
    reference = ROOT / ".release31/coach3"
    original = ROOT / ".nnue-base/coach3"
    candidate = ROOT / "coach3"
    search37 = []
    for line in (reference / "reference-inputs/coach2-search-jobs.tsv").read_text().splitlines():
        if line.strip():
            ident, fen, moves, depth = line.split("\t")
            search37.append((ident, fen, moves, depth))
    assert len(search37) == 37
    import chess
    rc57 = [(i, f, m, "10") for i, f, m, _d in search37]
    for row in json.loads((reference / "reference-inputs/coach31-sts20.json").read_text())["positions"]:
        board, ops = chess.Board.from_epd(row["epd"])
        rc57.append((ops["id"], board.fen(), "", "10"))
    assert len(rc57) == 57

    release = build(reference, "coach3-corrhist,coach3-king-safety", "release")
    old = build(original, "coach3-corrhist,coach4-nnue", "base")
    new = build(candidate, "coach3-corrhist,coach4-nnue,coach3-king-safety", "merged")

    nets = []
    hand = OUT / "test-net.bin"
    subprocess.run([sys.executable, "coach4/tools/make_test_net.py", str(hand)], check=True)
    nets.append(("handmade", hand, "all"))
    for name, hidden, qb, seed in [("random256", 256, 64, 1), ("random512q128", 512, 128, 2)]:
        path = OUT / f"{name}.bin"
        subprocess.run([sys.executable, "coach4/ks-merge/make_random_net.py", str(path), "--hidden", str(hidden),
                        "--qb", str(qb), "--seed", str(seed)], check=True)
        nets.append((name, path, "search37"))
    for i, extra in enumerate(p for p in os.environ.get("COACH4_EXTRA_NETS", "").split(os.pathsep) if p):
        nets.append((f"extra{i + 1}", Path(extra), "all"))

    reports = []
    for pack, rows in [("search37", search37), ("RC57", rc57)]:
        reports.append(compare(f"{pack}-fallback", rows, release, new))
        for name, net, packs in nets:
            if packs != "all" and packs != pack:
                continue
            reports.append(compare(f"{pack}-nnue-{name}", rows, old, new, net))
            reports.append(compare(f"{pack}-nnue-ks-off-{name}", rows, new, new, net,
                                   right_extra=("setoption name KingSafety value false",)))
    summary = {
        "base": BASE, "release": "8be187e", "comparisons": reports,
        "nets": {name: hashlib.sha256(path.read_bytes()).hexdigest() for name, path, _packs in nets},
        "netPolicy": "Hand-made and random nets are fixtures, not trained nets; extra nets come from COACH4_EXTRA_NETS.",
        "allIdentical": all(not r["differences"] for r in reports), "gamesStarted": 0,
    }
    (OUT / "summary.json").write_text(json.dumps(summary, indent=2))
    print("KS_MERGE " + json.dumps({k: v for k, v in summary.items() if k != "comparisons"}), flush=True)
    assert summary["allIdentical"]


if __name__ == "__main__":
    main()
