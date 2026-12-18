"""Compare default 3.1 RC PGO with the exact original KS pack; no games."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tomllib
import chess
import chess.engine

ROOT = Path.cwd()
SRC = ROOT / "coach3"
OUT = ROOT / "rc-evidence"
OUT.mkdir(exist_ok=True)
PIN = "bbfcf8405cce16444084eaf9fc1c2ed73fb43300"
KS_SHA = "e7b9f932ae776b40d707620dd5d3a35a55fe5a5e59925b43c9c942cb95ecae7b"

def dump(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

cargo = tomllib.loads((SRC / "Cargo.toml").read_text())
assert cargo["features"]["default"] == ["coach3-corrhist", "coach3-king-safety"]
assert cargo["package"]["default-run"] == "coach2-uci"
assert not any("nonpawn" in key or "mateguard" in key for key in cargo["features"])
source_files = list((ROOT / "ks-input").rglob("SOURCE-COMMIT.txt"))
assert len(source_files) == 1 and source_files[0].read_text(encoding="utf-8-sig").strip() == PIN
ks_paths = list((ROOT / "ks-input").rglob("coach3-v3.exe"))
assert len(ks_paths) == 1 and sha(ks_paths[0]) == KS_SHA

pgo_base = Path(os.environ["CARGO_TARGET_DIR"])
record_path = pgo_base / "pgo-corrhist-build.json"
record = json.loads(record_path.read_text())
assert record["cpu"] == "x86-64-v3" and record["pext"] is False
assert set(record["features"].split(",")) == set(cargo["features"]["default"])
pgo = Path(record["binaries"]["coach2-uci"]["path"])
assert sha(pgo) == record["binaries"]["coach2-uci"]["sha256"]
ordinary = pgo_base / "ordinary-default" / "release" / "coach2-uci.exe"
subprocess.run(["cargo", "build", "--release", "--locked", "--bin", "coach2-uci",
                "--target-dir", str(pgo_base / "ordinary-default")], cwd=SRC, check=True)

cases = []
for line in (SRC / "reference-inputs/coach2-search-jobs.tsv").read_text().splitlines():
    if not line.strip():
        continue
    ident, fen, moves, original_depth = line.split("\t")
    board = chess.Board() if fen == "startpos" else chess.Board(fen)
    for uci in moves.split():
        board.push_uci(uci)
    cases.append({"group": "search37", "id": ident, "board": board, "originalDepth": int(original_depth)})
assert len(cases) == 37
selection = json.loads((SRC / "reference-inputs/coach31-sts20.json").read_text())
for entry in selection["positions"]:
    board, ops = chess.Board.from_epd(entry["epd"])
    assert ops["id"] == entry["id"] and board.is_valid()
    cases.append({"group": "sts20", "id": entry["id"], "board": board,
                  "sourceIndex": entry["sourceIndex"]})
assert len(cases) == 57

class Capture(chess.engine.UciProtocol):
    def __init__(self):
        super().__init__()
        self.newgames = 0
    def send_line(self, line):
        if line == "ucinewgame":
            self.newgames += 1
        super().send_line(line)

observed = {}
contracts = {}
for label, binary, king_safety in [
    ("rc-default-pgo", pgo, None),
    ("ks-pack-on", ks_paths[0], True),
    ("rc-ordinary-default", ordinary, None),
    ("rc-pgo-off", pgo, False),
    ("ks-pack-off", ks_paths[0], False),
]:
    rows = []
    with chess.engine.SimpleEngine.popen(Capture, str(binary.resolve()), timeout=600) as engine:
        assert engine.options["KingSafety"].default is (False if label.startswith("ks-pack") else True)
        assert engine.options["OpeningVariety"].default is True
        assert engine.options["TimeManagerV2"].default is False
        settings = {"Hash": 16, "OpeningVariety": False}
        if king_safety is not None:
            settings["KingSafety"] = king_safety
        engine.configure(settings)
        contracts[label] = {"path": str(binary), "sha256": sha(binary), "id": engine.id,
                            "settings": settings, "kingSafetyDefault": engine.options["KingSafety"].default,
                            "timeManagerV2Default": engine.options["TimeManagerV2"].default,
                            "openingVarietyDefault": engine.options["OpeningVariety"].default}
        for case in cases:
            board = case["board"]
            previous = engine.protocol.newgames
            result = engine.play(board, chess.engine.Limit(depth=10), game=object(), info=chess.engine.INFO_ALL)
            assert engine.protocol.newgames == previous + 1
            assert result.move in board.legal_moves, (label, case["id"], result.move)
            score = result.info["score"].pov(board.turn)
            pv = result.info.get("pv", [])
            replay = board.copy()
            for move in pv:
                assert move in replay.legal_moves
                replay.push(move)
            row = {"engine": label, "group": case["group"], "id": case["id"],
                   "initialFen": board.root().fen(), "moves": [m.uci() for m in board.move_stack],
                   "fen": board.fen(), "requestedDepth": 10, "depth": result.info["depth"],
                   "bestmove": result.move.uci(), "nodes": result.info["nodes"],
                   "scoreCp": score.score(), "scoreMate": score.mate(),
                   "pv": [m.uci() for m in pv]}
            rows.append(row)
            print("RC_ROW " + json.dumps(row), flush=True)
    observed[label] = rows
    (OUT / (label + ".jsonl")).write_text("".join(json.dumps(row) + "\n" for row in rows))
comparisons = []
for a, b in [("rc-default-pgo", "ks-pack-on"), ("rc-default-pgo", "rc-ordinary-default"),
             ("rc-pgo-off", "ks-pack-off")]:
    differences = []
    for left, right in zip(observed[a], observed[b], strict=True):
        assert left["id"] == right["id"]
        fields = [field for field in ["bestmove", "nodes", "scoreCp", "scoreMate", "depth", "pv"]
                  if left[field] != right[field]]
        if fields:
            differences.append({"id": left["id"], "fields": fields, "left": left, "right": right})
    comparisons.append({"left": a, "right": b, "positions": 57, "differences": differences})
result = {"rcCommit": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
          "baseCommit": "c9578b6a66c74c3d269db01d9be2b978589b0379", "ksCommit": PIN,
          "ksPackRun": 50181314430, "requestedDepth": 10, "hashMB": 16, "threads": 1,
          "search37": 37, "sts20": 20, "contracts": contracts, "comparisons": comparisons,
          "pgoBuild": record, "searchJobsSha256": sha(SRC / "reference-inputs/coach2-search-jobs.tsv"),
          "stsSelectionSha256": sha(SRC / "reference-inputs/coach31-sts20.json"),
          "releaseGate": "HOLD: KS 60+0.6 PASS and Sir's explicit tag authorization required"}
dump(OUT / "summary.json", result)
print("RC_COMPARISON " + json.dumps(result), flush=True)
assert not any(comparison["differences"] for comparison in comparisons)
