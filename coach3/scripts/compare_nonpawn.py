"""Require old-pawn/off byte parity, validate legal outputs, report the 37 on changes."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path
import chess
from verify_coach2_search import parse_jobs, parse_rows, check_row

p = argparse.ArgumentParser(description=__doc__)
for name in ["base", "off", "on", "pgo-off", "pgo-on", "output"]:
    p.add_argument("--" + name, type=Path, required=True)
args = p.parse_args()
args.output.mkdir(parents=True, exist_ok=True)
root = Path(__file__).resolve().parent.parent


def run(exe, job_file, switch=()):
    data = (root / job_file).read_bytes()
    result = subprocess.run([str(exe.resolve()), *switch], input=data, capture_output=True,
                            check=True, timeout=1800)
    return result.stdout


jobs_file = "reference-inputs/coach2-search-jobs.tsv"
job_bytes = (root / jobs_file).read_bytes()
jobs = parse_jobs(job_bytes.decode())
base = run(args.base, jobs_file)
off = run(args.off, jobs_file)
on = run(args.on, jobs_file)
pgo_off = run(args.pgo_off, jobs_file)
pgo_on = run(args.pgo_on, jobs_file)
assert base == off, "feature-off search output differs byte-for-byte from unmodified a8e16d7 pawn build"
assert off == pgo_off, "pawn-only PGO v3 differs from ordinary release"
assert on == pgo_on, "non-pawn PGO v3 differs from ordinary release"
counts = {}
for mode, path in [("clock", "reference-inputs/coach2-clock-jobs.tsv"),
                   ("vclock", "reference-inputs/coach2-vclock-jobs.tsv")]:
    before = run(args.base, path, ("--" + mode,))
    after = run(args.off, path, ("--" + mode,))
    optimized = run(args.pgo_off, path, ("--" + mode,))
    assert before == after == optimized, mode + ": disabled pawn outputs differ"
    counts[mode] = len(parse_rows(before.decode()))
    (args.output / (mode + "-pawn-off.jsonl")).write_bytes(after)

before_rows = parse_rows(base.decode())
after_rows = parse_rows(on.decode())
assert len(before_rows) == len(after_rows) == len(jobs) == 37
positions = [line.split("\t") for line in job_bytes.decode().splitlines() if line.strip()]
report_rows = []
for job, fields, before, after in zip(jobs, positions, before_rows, after_rows):
    board = chess.Board() if fields[1] == "startpos" else chess.Board(fields[1])
    for move in fields[2].split():
        board.push_uci(move)
    for row in [before, after]:
        check_row(row, job)
        assert row["best"] is None or chess.Move.from_uci(row["best"]) in board.legal_moves
        for entry in row["root"]:
            assert chess.Move.from_uci(entry[0]) in board.legal_moves
        replay = board.copy()
        for move in row["pv"]:
            replay.push_uci(move)
    report_rows.append({"id": before["id"], "fen": fields[1], "moves": fields[2], "depth": job["depth"],
                        "pawnNodes": before["nodes"], "nonpawnNodes": after["nodes"],
                        "pawnLeafNodes": before["leafNodes"], "nonpawnLeafNodes": after["leafNodes"],
                        "pawnBest": before["best"], "nonpawnBest": after["best"],
                        "pawnScore": before["score"], "nonpawnScore": after["score"],
                        "changedBest": before["best"] != after["best"]})
for name, data in [("base-pawn", base), ("off-pawn", off), ("on-nonpawn", on),
                   ("pgo-off-pawn", pgo_off), ("pgo-on-nonpawn", pgo_on)]:
    (args.output / (name + ".jsonl")).write_bytes(data)
report = {"rows": report_rows, "offByteParity": True, "pgoByteParity": True,
          "clockRows": counts["clock"], "virtualClockRows": counts["vclock"],
          "changedMoves": sum(r["changedBest"] for r in report_rows),
          "pawnNodes": sum(r["pawnNodes"] for r in report_rows),
          "nonpawnNodes": sum(r["nonpawnNodes"] for r in report_rows),
          "pawnLeafNodes": sum(r["pawnLeafNodes"] for r in report_rows),
          "nonpawnLeafNodes": sum(r["nonpawnLeafNodes"] for r in report_rows),
          "jobsSha256": hashlib.sha256(job_bytes).hexdigest(),
          "executableSha256": {name: hashlib.sha256(path.read_bytes()).hexdigest()
                               for name, path in [("base", args.base), ("off", args.off),
                                                  ("on", args.on), ("pgoOff", args.pgo_off),
                                                  ("pgoOn", args.pgo_on)]}}
(args.output / "comparison.json").write_text(json.dumps(report, indent=2) + "\n")
print("NONPAWN_COMPARISON " + json.dumps(report), flush=True)
