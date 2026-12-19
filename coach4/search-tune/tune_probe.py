"""Checks that every Tune_ option of a re-tune build (feature coach4-tune)
really changes the search: no games, only fixed-depth searches through the
real coach2-uci binary, the same way fastchess drives it.

For each of the 17 settings, at its min and at its max, the node counts of a
set of fixed-depth searches must differ from the defaults' on at least one
position. A setting that silently stopped applying (a constant left in the
search, or a value read on the wrong thread) gives the defaults' counts.

One exception, by design: HISTORY_MAX_BONUS caps the history bonus
min(value, depth^2), so it only acts at a remaining depth of sqrt(value) or
more (10 for the min of 100, 20 for the default 400, 29 for the max of 800).
Its min is checked at depth 13 on one position; its max cannot act at any
depth a probe (or a fast game) reaches, so it is reported, not required.

Usage: python tune_probe.py <coach2-uci with coach4-tune> [--depth 8] [--net quantised.bin]
Needs only Python 3; runs about 35 searches per setting value.
"""
import json
import re
import subprocess
import sys

POSITIONS = [
    "position startpos moves e2e4 e7e5 g1f3 b8c6 f1b5",
    "position fen r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "position fen r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N2N2/PP2BPPP/R2QKB1R w KQ - 0 8",
    "position fen r1b1kb1r/ppp2ppp/2n5/3qp3/8/2N2N2/PPPP1PPP/R1BQKB1R w KQkq - 0 6",
    "position fen rnb1kbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 3",
    "position fen 2r3k1/1q3ppp/p2p4/1p1Pp3/4P3/1P1Q1N2/P4PPP/2R3K1 b - - 0 24",
    "position fen 8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "position fen 6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1",
    # Black a knight down: null move is allowed only while beta > -margin.
    "position fen r1bqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
    # More where the null-move decisive margin binds (one side 2 to 9 pawns
    # down) and where rooks and queens can take defended pawns and rooks
    # (SEE -250 to -500, the qsearch threshold's range).
    "position fen 3r2k1/pp3ppp/2p5/8/2P5/1P3N2/P4PPP/3R2K1 w - - 0 1",
    "position fen rnbqkbnr/pp3ppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "position fen 1k6/pp3r2/2p5/8/8/2P5/PP3R2/1K6 w - - 0 1",
    "position fen r2q1rk1/ppp2ppp/2n1b3/3pP3/3P4/2PB1N2/P4PPP/R2Q1RK1 b - - 0 1",
    "position fen 2r2rk1/pp2qppp/2n1pn2/2bp4/3P4/2NBPN2/PPQ2PPP/2R2RK1 w - - 0 1",
]
# name: (depth, positions, which values must change the search)
SPECIAL = {"HISTORY_MAX_BONUS": (13, POSITIONS[:1], ("min",))}


def params_of(exe):
    out = subprocess.run([exe], input=b"uci\nquit\n", capture_output=True, timeout=60).stdout.decode()
    found = re.findall(r"option name Tune_(\S+) type spin default (-?\d+) min (-?\d+) max (-?\d+)", out)
    return [(n, int(d), int(lo), int(hi)) for n, d, lo, hi in found]


def nodes(exe, depth, setup, positions=None):
    positions = positions or POSITIONS
    cmds = ["uci", "setoption name Hash value 16", *setup, "isready"]
    for pos in positions:
        cmds += ["ucinewgame", pos, f"go depth {depth}", "isready"]
    cmds.append("quit")
    out = subprocess.run([exe], input=("\n".join(cmds) + "\n").encode(), capture_output=True,
                         timeout=1800).stdout.decode()
    counts, last = [], None
    for line in out.splitlines():
        m = re.match(rf"info depth {depth} .*?nodes (\d+)", line)
        if m:
            last = int(m.group(1))
        elif line.startswith("bestmove"):
            counts.append(last)
            last = None
    if len(counts) != len(positions) or None in counts:
        raise SystemExit(f"{exe} did not finish every search:\n{out[-2000:]}")
    return counts


def probe(exe, depth=8, net=None):
    base = [f"setoption name EvalFile value {net}"] if net else []
    params = params_of(exe)
    if len(params) != 17:
        raise SystemExit(f"{exe} lists {len(params)} Tune_ options, not 17")
    defaults = {(depth, len(POSITIONS)): nodes(exe, depth, base)}
    rows, ok = [], True
    for name, default, lo, hi in params:
        d, positions, required = SPECIAL.get(name, (depth, POSITIONS, ("min", "max")))
        key = (d, len(positions))
        if key not in defaults:
            defaults[key] = nodes(exe, d, base, positions)
        row = {"name": name, "default": default, "depth": d}
        text = []
        for label, value in (("min", lo), ("max", hi)):
            if label not in required:
                row[label] = {"value": value, "checked": False}
                text.append(f"{label} {value:>5}: cannot act below depth {int(value ** 0.5) + 1}, not checked")
                continue
            got = nodes(exe, d, base + [f"setoption name Tune_{name} value {value}"], positions)
            changed = sum(a != b for a, b in zip(got, defaults[key]))
            row[label] = {"value": value, "positionsChanged": changed}
            ok &= changed > 0
            text.append(f"{label} {value:>5}: {changed} of {len(positions)} changed")
        rows.append(row)
        print(f"{name:32} " + ", ".join(text) + ("" if d == depth else f" (depth {d})"), flush=True)
    return {"depth": depth, "net": net, "positions": len(POSITIONS),
            "defaultNodes": defaults[(depth, len(POSITIONS))],
            "settings": rows, "ok": bool(ok)}


def main():
    args = sys.argv[1:]
    if not args:
        raise SystemExit(__doc__)
    exe, depth, net = args[0], 8, None
    if "--depth" in args:
        depth = int(args[args.index("--depth") + 1])
    if "--net" in args:
        net = args[args.index("--net") + 1]
    report = probe(exe, depth, net)
    print("TUNE_PROBE " + json.dumps({"ok": report["ok"]}))
    print("Every Tune_ setting changes the search." if report["ok"]
          else "Some Tune_ setting did not change any search: see above (0 of N).")
    sys.exit(0 if report["ok"] else 1)


if __name__ == "__main__":
    main()
