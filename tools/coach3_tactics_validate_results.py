"""Validate committed observations without running any engine or games."""
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import re
import urllib.request
import chess

root = Path("coach3/results/tactics-bench")
manifest = json.loads((root / "manifest.json").read_text())
suite = manifest["suites"][0]
with urllib.request.urlopen(suite["url"], timeout=90) as response:
    data = response.read()
assert hashlib.sha256(data).hexdigest() == suite["sha256"]
cases = {}
for line in data.decode("utf-8-sig").splitlines():
    if not line.strip():
        continue
    board, ops = chess.Board.from_epd(line)
    points = {}
    for item in ops["c0"].split(","):
        san, value = item.strip().rsplit("=", 1)
        points[board.parse_san(san).uci()] = int(value)
    cases[ops["id"]] = (board, ops, points)
assert len(cases) == 1500
rows = [json.loads(line) for path in sorted((root / "raw").glob("*.jsonl"))
        for line in path.read_text().splitlines() if line.strip()]
assert len(rows) == 24000
lookup = {}
theme_points = defaultdict(int)
theme_counts = defaultdict(int)
theme_solved = defaultdict(int)
totals = defaultdict(lambda: [0, 0, 0])
for row in rows:
    key = (row["suite"], row["mode"], row["engine"], row["repeat"], row["id"])
    assert key not in lookup
    lookup[key] = row
    board, ops, points = cases[row["id"]]
    assert board.fen() == row["fen"]
    move = chess.Move.from_uci(row["move"])
    assert move in board.legal_moves
    solved = move in ops["bm"] and move not in ops.get("am", [])
    awarded = 0 if move in ops.get("am", []) else points.get(row["move"], 0)
    assert row["solved"] == solved and row["points"] == awarded
    probe = board.copy()
    for uci in row["pv"]:
        pv_move = chess.Move.from_uci(uci)
        assert pv_move in probe.legal_moves
        probe.push(pv_move)
    number = int(re.match(r"STS\(v(\d+)\.", row["theme"])[1])
    assert 1 <= number <= 15
    theme = (row["mode"], row["engine"], row["repeat"], number)
    theme_points[theme] += awarded
    theme_counts[theme] += 1
    theme_solved[theme] += solved
    total = totals[(row["suite"], row["mode"], row["engine"], row["repeat"])]
    total[0] += 1
    total[1] += awarded
    total[2] += solved
assert len(theme_counts) == 240 and set(theme_counts.values()) == {100}
assert len(totals) == 16 and all(total[0] == 1500 for total in totals.values())
for row in rows:
    if row["mode"] == "depth" and row["repeat"] == 0:
        again = lookup[("STS", "depth", row["engine"], 1, row["id"])]
        for field in ["move", "points", "solved", "scoreCp", "scoreMate", "depth", "nodes", "pv"]:
            assert row[field] == again[field], (row["id"], field)
summary = json.loads((root / "summary.json").read_text())
for row in summary["tables"]:
    assert totals[(row["suite"], row["mode"], row["engine"], row["repeat"])] == [row["positions"], row["points"], row["solved"]]
themes = json.loads((root / "themes.json").read_text())
assert len(themes) == 240
for row in themes:
    key = (row["mode"], row["engine"], row["repeat"], row["themeNumber"])
    assert row["points"] == theme_points[key] and row["solved"] == theme_solved[key]
    assert row["count"] == 100
# Explicit regression: two upstream theme-3 spellings must be a single theme.
assert len(next(row["sourceLabels"] for row in themes if row["themeNumber"] == 3)) == 2
expected = {}
for row in rows:
    if row["engine"] == "release":
        continue
    base = lookup[("STS", row["mode"], "release", row["repeat"], row["id"])]
    if any(row[field] != base[field] for field in ["move", "points", "solved"]):
        expected[(row["mode"], row["engine"], row["repeat"], row["id"])] = row
different = json.loads((root / "differences.json").read_text())
assert len(different) == len(expected) == 3063
for row in different:
    source = expected.pop((row["mode"], row["engine"], row["repeat"], row["id"]))
    base = lookup[("STS", row["mode"], "release", row["repeat"], row["id"])]
    assert row["candidateMove"] == source["move"] and row["releaseMove"] == base["move"]
    assert row["candidatePoints"] == source["points"] and row["releasePoints"] == base["points"]
assert not expected
for outcome in json.loads((root / "solved-gains-losses.json").read_text()):
    gained, lost = [], []
    for case in cases:
        source = lookup[("STS", outcome["mode"], outcome["engine"], outcome["repeat"], case)]
        base = lookup[("STS", outcome["mode"], "release", outcome["repeat"], case)]
        if source["solved"] and not base["solved"]:
            gained.append(case)
        if base["solved"] and not source["solved"]:
            lost.append(case)
    assert sorted(gained) == sorted(outcome["candidateOnlySolved"])
    assert sorted(lost) == sorted(outcome["releaseOnlySolved"])
assert manifest["nodePass"] == "unsupported by v3.0.0"
assert manifest["skippedSuites"][0]["status"] == "skipped"
print("VALIDATED: 24000 searches; 1500 positions; 15 themes; 6000 exact depth pairs; 3063 differences; legal moves/PVs; native scores; gains/losses. No engine executed.")
