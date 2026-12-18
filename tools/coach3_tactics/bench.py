"""Sequential UCI EPD diagnostic; one active engine search on each CI runner."""
import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import platform
import time
import chess
import chess.engine

def read_cases(path, suite):
    cases = []
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        if not line.strip():
            continue
        board, ops = chess.Board.from_epd(line)
        assert board.is_valid()
        bm = {move.uci() for move in ops.get("bm", [])}
        am = {move.uci() for move in ops.get("am", [])}
        points = {}
        if suite == "STS":
            for item in ops["c0"].split(","):
                move, value = item.strip().rsplit("=", 1)
                points[board.parse_san(move).uci()] = int(value)
            assert max(points.values()) == 10
        else:
            assert bm
            points = {move: 1 for move in bm - am}
        cases.append({"id": ops["id"], "fen": board.fen(), "bm": sorted(bm), "am": sorted(am),
                      "points": points, "theme": ops["id"].rsplit(".", 1)[0]})
    assert len({case["id"] for case in cases}) == len(cases)
    return cases

class Capture(chess.engine.UciProtocol):
    def __init__(self):
        super().__init__()
        self.newgames = 0
        self.last_go = None
        self.rejected = []
    def send_line(self, line):
        if line == "ucinewgame":
            self.newgames += 1
        if line.startswith("go "):
            self.last_go = line
        super().send_line(line)
    def line_received(self, line):
        if "not supported" in line or "unsupported" in line.lower():
            self.rejected.append(line)
        super().line_received(line)

def run(args):
    root = Path("bench-input")
    manifest = json.loads((root / "manifest.json").read_text())
    output = Path("bench-output")
    output.mkdir(exist_ok=True)
    path = output / (args.mode + "-" + str(args.shard) + ".jsonl")
    started = time.monotonic()
    count = 0
    with path.open("w", encoding="utf-8") as stream:
        for suite in manifest["suites"]:
            data = (root / suite["file"]).read_bytes()
            assert hashlib.sha256(data).hexdigest() == suite["sha256"]
            cases = read_cases(root / suite["file"], suite["id"])
            selected = [case for i, case in enumerate(cases) if i % args.shards == args.shard]
            for repeat in range(2):
                entries = manifest["engines"] if repeat == 0 else list(reversed(manifest["engines"]))
                for entry in entries:
                    binary = root / (entry["id"] + ".exe")
                    assert hashlib.sha256(binary.read_bytes()).hexdigest() == entry["sha256"]
                    with chess.engine.SimpleEngine.popen(Capture, str(binary.resolve()), timeout=300) as engine:
                        engine.configure(entry["configuredOptions"])
                        for case in selected:
                            board = chess.Board(case["fen"])
                            previous_newgames = engine.protocol.newgames
                            limit = chess.engine.Limit(time=1.0) if args.mode == "time" else chess.engine.Limit(depth=10)
                            before = time.monotonic()
                            result = engine.play(board, limit, game=object(), info=chess.engine.INFO_ALL)
                            elapsed = time.monotonic() - before
                            assert engine.protocol.newgames == previous_newgames + 1, "missing ucinewgame"
                            assert not engine.protocol.rejected
                            assert result.move in board.legal_moves, (entry["id"], case["id"], result.move)
                            expected_go = "go movetime 1000" if args.mode == "time" else "go depth 10"
                            assert engine.protocol.last_go == expected_go
                            pv = result.info.get("pv", [])
                            check = board.copy()
                            for move in pv:
                                assert move in check.legal_moves, (case["id"], "illegal PV", move)
                                check.push(move)
                            move = result.move.uci()
                            score = result.info.get("score")
                            score = score.pov(board.turn) if score else None
                            row = {"suite": suite["id"], "id": case["id"], "theme": case["theme"],
                                   "fen": case["fen"], "engine": entry["id"], "mode": args.mode,
                                   "repeat": repeat, "move": move, "san": board.san(result.move),
                                   "solved": move in case["bm"] and move not in case["am"],
                                   "points": 0 if move in case["am"] else case["points"].get(move, 0),
                                   "depth": result.info.get("depth"), "nodes": result.info.get("nodes"),
                                   "scoreCp": score.score() if score else None,
                                   "scoreMate": score.mate() if score else None,
                                   "pv": [move.uci() for move in pv], "engineTime": result.info.get("time"),
                                   "wallSeconds": round(elapsed, 6), "shard": args.shard}
                            stream.write(json.dumps(row, separators=(",", ":")) + "\n")
                            stream.flush()
                            print("TACTICS_ROW " + json.dumps(row, separators=(",", ":")), flush=True)
                            count += 1
    timing = {"mode": args.mode, "shard": args.shard, "rows": count,
              "wallSeconds": time.monotonic() - started, "platform": platform.platform()}
    (output / (args.mode + "-" + str(args.shard) + "-host.json")).write_text(json.dumps(timing, indent=2))
    print("TACTICS_SHARD " + json.dumps(timing), flush=True)

def aggregate(args):
    manifest = json.loads(Path("bench-input/manifest.json").read_text())
    rows = []
    for path in sorted(Path("all-results").rglob("*.jsonl")):
        rows.extend(json.loads(line) for line in path.read_text().splitlines() if line.strip())
    expected = sum(s["count"] for s in manifest["suites"]) * 4 * 2 * 2
    assert len(rows) == expected, (len(rows), expected)
    by_key = {}
    for row in rows:
        key = (row["suite"], row["id"], row["mode"], row["engine"], row["repeat"])
        assert key not in by_key
        by_key[key] = row
    differences = []
    deterministic = []
    for row in rows:
        if row["repeat"] != 0:
            continue
        again = by_key[(*((row["suite"], row["id"], row["mode"], row["engine"])), 1)]
        if row["mode"] == "depth":
            fields = ["move", "points", "solved", "scoreCp", "scoreMate", "depth", "nodes", "pv"]
            delta = [field for field in fields if row[field] != again[field]]
            if delta:
                deterministic.append({"suite": row["suite"], "id": row["id"], "engine": row["engine"], "fields": delta})
        if row["engine"] != "release":
            baseline = by_key[(row["suite"], row["id"], row["mode"], "release", 0)]
            if any(row[field] != baseline[field] for field in ("move", "points", "solved")):
                differences.append({"suite": row["suite"], "id": row["id"], "mode": row["mode"],
                                    "engine": row["engine"], "candidateMove": row["move"],
                                    "releaseMove": baseline["move"], "candidatePoints": row["points"],
                                    "releasePoints": baseline["points"], "candidateSolved": row["solved"],
                                    "releaseSolved": baseline["solved"]})
    groups = defaultdict(list)
    themes = defaultdict(int)
    for row in rows:
        groups[(row["suite"], row["mode"], row["engine"], row["repeat"])].append(row)
        themes[(row["suite"], row["mode"], row["engine"], row["repeat"], row["theme"])] += row["points"]
    summaries = []
    for (suite, mode, engine, repeat), observed in sorted(groups.items()):
        maximum = len(observed) * (10 if suite == "STS" else 1)
        points = sum(row["points"] for row in observed)
        control = groups[(suite, mode, "release", repeat)]
        summaries.append({"suite": suite, "mode": mode, "engine": engine, "repeat": repeat,
                          "positions": len(observed), "solved": sum(row["solved"] for row in observed),
                          "points": points, "max": maximum, "percent": 100 * points / maximum,
                          "deltaVsRelease": points - sum(row["points"] for row in control),
                          "totalWallSeconds": sum(row["wallSeconds"] for row in observed)})
    summary = {"tables": summaries, "depthRepeatDifferences": deterministic,
               "differentPositions": len(differences), "rawRows": len(rows),
               "totalSearchWallSeconds": sum(row["wallSeconds"] for row in rows),
               "nodePass": "unsupported by v3.0.0",
               "interpretation": "Tactics/strategic diagnostic, not an Elo estimate. The 1,500-game pack rule still decides."}
    out = Path("final-results")
    out.mkdir(exist_ok=True)
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    (out / "differences.json").write_text(json.dumps(differences, indent=2) + "\n")
    (out / "themes.json").write_text(json.dumps([{"suite": k[0], "mode": k[1], "engine": k[2], "repeat": k[3], "theme": k[4], "points": v} for k, v in sorted(themes.items())], indent=2) + "\n")
    print("TACTICS_SUMMARY " + json.dumps(summary), flush=True)
    for difference in differences:
        print("TACTICS_DIFFERENCE " + json.dumps(difference), flush=True)
    assert not deterministic, "Depth repeats differ; report rather than silently call deterministic"

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["run", "aggregate"])
    parser.add_argument("--mode", choices=["time", "depth"])
    parser.add_argument("--shard", type=int)
    parser.add_argument("--shards", type=int, default=16)
    args = parser.parse_args()
    run(args) if args.action == "run" else aggregate(args)
