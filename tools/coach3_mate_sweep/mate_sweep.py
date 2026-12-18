"""Preregister, freeze, and measure mate/PV timing without changing engine code."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import random
import subprocess
import sys
import time

import chess
import chess.engine

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PLAN = json.loads((HERE / "plan.json").read_text())
FIXTURES = HERE / "fixtures.json"
OUT = ROOT / "mate-sweep-artifacts"
MATE_THRESHOLD = 90_000
MATE = 100_000


def dump(path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, indent=2) + "\n")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def source_guard():
    base = PLAN["baseCommit"]
    changed = subprocess.run(["git", "diff", "--name-only", base, "HEAD"], cwd=ROOT,
                             capture_output=True, text=True, check=True).stdout.splitlines()
    allowed = "tools/coach3_mate_sweep/"
    assert all(p.startswith(allowed) or p == ".github/workflows/coach3-mate-sweep.yml"
               for p in changed), ("out of diagnostic scope", changed)
    return subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT,
                          capture_output=True, text=True, check=True).stdout.strip()


def replay(fen, pv):
    board = chess.Board(fen)
    past_draw = False
    for uci in pv:
        if (board.is_game_over(claim_draw=False) or board.is_fifty_moves()
                or board.is_repetition(3)):
            past_draw = True
        board.push_uci(uci)
    winner = None
    if board.is_checkmate() and not past_draw:
        winner = "black" if board.turn == chess.WHITE else "white"
    return {"pvCheckmate": winner is not None, "pvWinner": winner,
            "pvPlies": len(pv), "pvPastRuleDraw": past_draw, "pvTerminalFen": board.fen()}


def freeze():
    assert not FIXTURES.exists(), "Never regenerate a frozen corpus"
    OUT.mkdir(exist_ok=True)
    rng = random.Random(PLAN["seed"])
    engine = chess.engine.SimpleEngine.popen_uci("/usr/games/stockfish")
    oracle_id = dict(engine.id)
    assert oracle_id["name"] == PLAN["oracleName"], oracle_id
    engine.configure({"Threads": 1, "Hash": PLAN["hashMB"]})
    observations = 0

    def corroborate(board, expected=None):
        nonlocal observations
        records = []
        for depth in PLAN["corroborationDepths"]:
            engine.configure({"Clear Hash": None})
            info = engine.analyse(board, chess.engine.Limit(depth=depth, nodes=PLAN["corroborationNodes"]))
            observations += 1
            mate = info["score"].pov(board.turn).mate()
            if info.get("depth", 0) < depth or mate is None or not 2 <= abs(mate) <= 8:
                return None
            if expected is not None and mate != expected:
                return None
            pv = [m.uci() for m in info.get("pv", [])]
            terminal = replay(board.fen(), pv)
            winner = ("white" if board.turn else "black") if mate > 0 else ("black" if board.turn else "white")
            if not terminal["pvCheckmate"] or terminal["pvWinner"] != winner:
                return None
            records.append({"depth": info["depth"], "nodes": info.get("nodes"), "mate": mate, "pv": pv})
            expected = mate
        return records

    fixtures = []
    for s in PLAN["sentinels"]:
        board = chess.Board(s["fen"])
        assert board.is_valid()
        records = corroborate(board, s["expectedMate"])
        assert records is not None, ("sentinel oracle changed; do not replace it", s)
        fixtures.append({**s, "family": "prior-sentinel", "oracle": records,
                         "hasPawns": bool(board.pawns), "candidateIndex": None})
    counts = Counter()
    families = Counter()
    rejected = Counter()
    pawnless = 0
    seen = {f["fen"] for f in fixtures}
    for trial in range(PLAN["maxCandidates"]):
        family = PLAN["materialFamilies"][trial % len(PLAN["materialFamilies"])]
        if families[family] >= PLAN["maxPerFamily"]:
            continue
        if family == "Q|" and families[family] >= PLAN["maxNewKqk"]:
            continue
        if "p" not in family and pawnless >= PLAN["maxNewPawnless"]:
            continue
        own, opponent = family.split("|")
        squares = rng.sample(range(64), 2 + len(own) + len(opponent))
        board = chess.Board(None)
        for sq, piece in zip(squares, "Kk" + own + opponent):
            board.set_piece_at(sq, chess.Piece.from_symbol(piece))
        board.turn = chess.WHITE
        if trial % 2:
            board = board.mirror()
        if not board.is_valid() or board.is_game_over():
            rejected["illegal_or_terminal"] += 1
            continue
        fen = board.fen()
        if fen in seen:
            rejected["duplicate"] += 1
            continue
        engine.configure({"Clear Hash": None})
        info = engine.analyse(board, chess.engine.Limit(depth=PLAN["screenDepth"], nodes=PLAN["screenNodes"]))
        observations += 1
        mate = info["score"].pov(board.turn).mate()
        if mate not in PLAN["mateLengths"]:
            rejected["not_screen_mate_2_to_8"] += 1
            continue
        if counts[mate] >= PLAN["newPerMateLength"]:
            rejected["length_quota_full"] += 1
            continue
        records = corroborate(board, mate)
        if records is None:
            rejected["oracle_unstable_or_uncompleted"] += 1
            continue
        counts[mate] += 1
        families[family] += 1
        pawnless += not bool(board.pawns)
        seen.add(fen)
        f = {"id": "mixed-%03d" % (len(fixtures) - 1), "fen": fen, "expectedMate": mate,
             "family": family, "hasPawns": bool(board.pawns), "oracle": records,
             "candidateIndex": trial}
        fixtures.append(f)
        print("SELECTED " + json.dumps({"id": f["id"], "mate": mate, "family": family,
                                        "selected": len(fixtures), "candidate": trial}), flush=True)
        if len(fixtures) == PLAN["total"]:
            break
    engine.quit()
    assert len(fixtures) == PLAN["total"], (len(fixtures), counts, families, rejected)
    assert all(counts[n] == PLAN["newPerMateLength"] for n in PLAN["mateLengths"])
    corpus = {"schema": 1, "baseCommit": PLAN["baseCommit"], "planSha256": sha(HERE / "plan.json"),
              "oracle": oracle_id, "oracleBinarySha256": sha(Path("/usr/games/stockfish")),
              "source": source_guard(), "selectionSeed": PLAN["seed"],
              "selectionCounts": dict(counts), "families": dict(families),
              "rejected": dict(rejected), "oracleCalls": observations,
              "fixtures": fixtures}
    dump(OUT / "fixtures.json", corpus)
    print("FROZEN_FIXTURES " + json.dumps(corpus), flush=True)
    print("FIXTURE_BYTES_SHA256 " + sha(OUT / "fixtures.json"), flush=True)


def validate_corpus():
    corpus = json.loads(FIXTURES.read_text())
    assert corpus["baseCommit"] == PLAN["baseCommit"]
    assert corpus["planSha256"] == sha(HERE / "plan.json")
    fixtures = corpus["fixtures"]
    assert len(fixtures) == PLAN["total"]
    assert len({f["id"] for f in fixtures}) == len(fixtures)
    assert len({f["fen"] for f in fixtures}) == len(fixtures)
    assert corpus["oracle"]["name"] == PLAN["oracleName"]
    for f in fixtures:
        board = chess.Board(f["fen"])
        assert board.is_valid()
        assert 2 <= abs(f["expectedMate"]) <= 8
        assert [r["depth"] >= d for r, d in zip(f["oracle"], PLAN["corroborationDepths"])] == [True, True]
        for r in f["oracle"]:
            assert r["mate"] == f["expectedMate"]
            assert replay(f["fen"], r["pv"])["pvCheckmate"]
    return corpus


def observation(row, fixture, requested):
    assert row["depth"] <= requested
    board = chess.Board(fixture["fen"])
    if row["best"] is not None:
        assert chess.Move.from_uci(row["best"]) in board.legal_moves
    terminal = replay(fixture["fen"], row["pv"])
    root_winner = "white" if board.turn else "black"
    winner = root_winner if fixture["expectedMate"] > 0 else ("black" if board.turn else "white")
    mate_class = MATE_THRESHOLD <= abs(row["score"]) <= MATE
    side_score = row["score"] if board.turn == chess.WHITE else -row["score"]
    correct_sign = (side_score > 0) == (fixture["expectedMate"] > 0)
    result = {k: v for k, v in row.items() if k != "root"}
    result.update(terminal)
    result.update({"requestedDepth": requested, "scoreSideToMove": side_score, "mateClass": mate_class,
                   "referenceSignMate": mate_class and correct_sign,
                   "completeReferenceMatingPv": terminal["pvWinner"] == winner,
                   "wrongSignMate": mate_class and not correct_sign, "status": "ok"})
    return result


def measure(exe, fixture, timeout):
    records = []
    first_mate = None
    first_pv = None
    for depth in range(1, PLAN["maxRequestedDepth"] + 1):
        job = "%s-d%d\t%s\t\t%d\n" % (fixture["id"], depth, fixture["fen"], depth)
        start = time.monotonic()
        try:
            done = subprocess.run([str(exe.resolve())], input=job.encode(), capture_output=True,
                                  check=True, timeout=timeout)
            rows = [json.loads(line) for line in done.stdout.splitlines()]
            assert len(rows) == 1
            record = observation(rows[0], fixture, depth)
            record["stdoutSha256"] = hashlib.sha256(done.stdout).hexdigest()
            record["seconds"] = round(time.monotonic() - start, 3)
        except subprocess.TimeoutExpired:
            records.append({"requestedDepth": depth, "status": "timeout", "seconds": timeout})
            break
        except (subprocess.CalledProcessError, ValueError, AssertionError) as exc:
            records.append({"requestedDepth": depth, "status": "error", "error": repr(exc)})
            break
        records.append(record)
        if first_mate is None and record["referenceSignMate"]:
            first_mate = depth
        if first_pv is None and record["completeReferenceMatingPv"]:
            first_pv = depth
        if first_mate is not None and first_pv is not None:
            break
    complete = records[-1]["status"] == "ok" and (
        first_mate is not None and first_pv is not None
        or records[-1]["requestedDepth"] == PLAN["maxRequestedDepth"])
    return {"firstMateDepth": first_mate, "firstCompletePvDepth": first_pv,
            "completeMeasurement": complete, "rows": records}


def compare(off, pawn):
    if off is None and pawn is None:
        return "neither"
    if pawn is None:
        return "pawn_missing"
    if off is None:
        return "off_missing"
    return "later" if pawn > off else "earlier" if pawn < off else "equal"


def shard(index, binaries):
    corpus = validate_corpus()
    bins = {name: binaries / (name + "-lab") for name in PLAN["features"]}
    metadata = json.loads((binaries / "build.json").read_text())
    assert metadata["source"] == source_guard()
    assert metadata["baseCommit"] == PLAN["baseCommit"]
    assert metadata["fixturesSha256"] == sha(FIXTURES)
    for name, path in bins.items():
        assert sha(path) == metadata["binaries"][name]["sha256"]
        path.chmod(0o755)
    results = {"shard": index, "source": metadata["source"], "fixturesSha256": sha(FIXTURES),
               "build": metadata, "positions": []}
    output = OUT / ("shard-%02d.json" % index)
    for i, fixture in enumerate(corpus["fixtures"]):
        if i % PLAN["shards"] != index:
            continue
        item = {**fixture, "variants": {}}
        for name, exe in bins.items():
            item["variants"][name] = measure(exe, fixture, PLAN["searchTimeoutSeconds"])
        item["mateScoreComparison"] = compare(*[item["variants"][n]["firstMateDepth"] for n in ["off", "pawn"]])
        item["completePvComparison"] = compare(*[item["variants"][n]["firstCompletePvDepth"] for n in ["off", "pawn"]])
        results["positions"].append(item)
        dump(output, results)
        print("POSITION_RESULT " + json.dumps({k: v for k, v in item.items() if k not in ["oracle", "variants"]} |
              {"variants": {n: {k: v for k, v in data.items() if k != "rows"}
                            for n, data in item["variants"].items()}}), flush=True)


def build():
    corpus = validate_corpus()
    source = source_guard()
    OUT.mkdir(exist_ok=True)
    target = ROOT / ".mate-sweep-target"
    records = {}
    for name, features in PLAN["features"].items():
        dest = target / name
        subprocess.run(["cargo", "build", "--release", "--locked", "--no-default-features", "--features", features,
                        "--bin", "coach2-search-lab", "--target-dir", str(dest)], cwd=ROOT / "coach3", check=True)
        exe = dest / "release" / "coach2-search-lab"
        final = OUT / (name + "-lab")
        final.write_bytes(exe.read_bytes())
        records[name] = {"features": features, "sha256": sha(final)}
    rust = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout
    dump(OUT / "build.json", {"source": source, "baseCommit": PLAN["baseCommit"],
         "fixturesSha256": sha(FIXTURES), "hashMB": PLAN["hashMB"], "workers": 1,
         "freshSearchPerRequestedDepth": True, "binaries": records, "rust": rust})


def aggregate(input_dir):
    corpus = validate_corpus()
    paths = sorted(input_dir.glob("shard-*.json"))
    assert len(paths) == PLAN["shards"], paths
    shards = [json.loads(path.read_text()) for path in paths]
    assert sorted(s["shard"] for s in shards) == list(range(PLAN["shards"]))
    assert all(s["fixturesSha256"] == sha(FIXTURES) for s in shards)
    positions = [p for shard in shards for p in shard["positions"]]
    assert {p["id"] for p in positions} == {f["id"] for f in corpus["fixtures"]}
    assert len(positions) == PLAN["total"]
    positions.sort(key=lambda p: p["id"])
    counts = {field: dict(Counter(p[field] for p in positions))
              for field in ["mateScoreComparison", "completePvComparison"]}
    incomplete = [{"id": p["id"], "variant": n, "last": v["rows"][-1]}
                  for p in positions for n, v in p["variants"].items() if not v["completeMeasurement"]]
    wrong_sign = [{"id": p["id"], "variant": n, "depth": row["requestedDepth"], "score": row["score"]}
                  for p in positions for n, v in p["variants"].items() for row in v["rows"]
                  if row.get("wrongSignMate")]
    missing = {metric: [p["id"] for p in positions if p["variants"]["pawn"][metric] is None
                       and p["variants"]["pawn"]["completeMeasurement"]]
               for metric in ["firstMateDepth", "firstCompletePvDepth"]}
    data = {"baseCommit": PLAN["baseCommit"], "source": source_guard(), "fixturesSha256": sha(FIXTURES),
            "count": len(positions), "comparisonCounts": counts, "incomplete": incomplete,
            "wrongSignMate": wrong_sign, "pawnNotFoundThroughRequested16": missing,
            "positions": positions}
    dump(OUT / "results.json", data)
    compact = {k: v for k, v in data.items() if k != "positions"}
    compact["positions"] = [{k: v for k, v in p.items() if k not in ["oracle", "variants"]} |
        {"variants": {n: {k: v for k, v in x.items() if k != "rows"} for n, x in p["variants"].items()}}
        for p in positions]
    dump(OUT / "summary.json", compact)
    print("SWEEP_SUMMARY " + json.dumps(compact), flush=True)
    for p in positions:
        fields = ["requestedDepth", "depth", "best", "score", "scoreSideToMove", "pv", "pvCheckmate", "pvWinner",
                  "referenceSignMate", "completeReferenceMatingPv", "wrongSignMate", "nodes", "leafNodes", "stop", "status"]
        detail = {"id": p["id"], "variants": {n: {k: v for k, v in x.items() if k != "rows"} |
                  {"rows": [{k: v for k, v in row.items() if k in fields} for row in x["rows"]]}
                  for n, x in p["variants"].items()}}
        print("SWEEP_DETAIL " + json.dumps(detail), flush=True)
    assert not incomplete, "Censored observations are NOT counted as misses through depth 16"


def reanalyze(input_dir, binaries):
    """Normalize cached lab rows and repair only genuinely missing measurements."""
    corpus = validate_corpus()
    previous = [json.loads(path.read_text()) for path in sorted(input_dir.glob("shard-*.json"))]
    assert previous
    assert all(s["fixturesSha256"] == sha(FIXTURES) for s in previous)
    cache = {p["id"]: p for shard in previous for p in shard["positions"]}
    metadata = json.loads((binaries / "build.json").read_text())
    assert metadata["baseCommit"] == PLAN["baseCommit"]
    assert metadata["fixturesSha256"] == sha(FIXTURES)
    source_guard()
    bins = {n: binaries / (n + "-lab") for n in PLAN["features"]}
    for n, path in bins.items():
        assert sha(path) == metadata["binaries"][n]["sha256"]
        path.chmod(0o755)
    fixed = [{"shard": i, "source": metadata["source"], "fixturesSha256": sha(FIXTURES),
              "build": metadata, "positions": []} for i in range(PLAN["shards"])]
    repairs = []
    for i, fixture in enumerate(corpus["fixtures"]):
        p = cache.get(fixture["id"], {**fixture, "variants": {}})
        for name in PLAN["features"]:
            old = p["variants"].get(name, {"rows": []})
            rows = []
            for r in old["rows"]:
                if r["status"] != "ok":
                    rows.append(r)
                else:
                    rows.append({**r, **observation(r, fixture, r["requestedDepth"])})
            first_mate = next((r["requestedDepth"] for r in rows if r.get("referenceSignMate")), None)
            first_pv = next((r["requestedDepth"] for r in rows if r.get("completeReferenceMatingPv")), None)
            both = first_mate is not None and first_pv is not None
            stopping_depth = max(first_mate, first_pv) if both else PLAN["maxRequestedDepth"]
            selected = [r for r in rows if r["requestedDepth"] <= stopping_depth]
            complete = both or (bool(selected) and selected[-1]["status"] == "ok"
                               and selected[-1]["requestedDepth"] == PLAN["maxRequestedDepth"])
            if not complete:
                # Resource-only repair: same fixture, binary, Hash and requested depths.
                # Raise the process deadline, never turn a timeout into a mate miss.
                new = measure(bins[name], fixture, 1200)
                prior = {r["requestedDepth"]: r for r in rows if r["status"] == "ok"}
                for r in new["rows"]:
                    if r["status"] == "ok" and r["requestedDepth"] in prior:
                        assert r["stdoutSha256"] == prior[r["requestedDepth"]]["stdoutSha256"]
                p["variants"][name] = new
                repairs.append({"id": fixture["id"], "variant": name,
                                "complete": new["completeMeasurement"], "timeoutSeconds": 1200})
                print("REPAIR " + json.dumps(repairs[-1]), flush=True)
            else:
                p["variants"][name] = {"firstMateDepth": first_mate, "firstCompletePvDepth": first_pv,
                                      "rows": selected, "unneededTrailingObservations": len(rows) - len(selected),
                                      "completeMeasurement": True, "reusedOriginalSearches": True}
        p["mateScoreComparison"] = compare(p["variants"]["off"]["firstMateDepth"], p["variants"]["pawn"]["firstMateDepth"])
        p["completePvComparison"] = compare(p["variants"]["off"]["firstCompletePvDepth"], p["variants"]["pawn"]["firstCompletePvDepth"])
        fixed[i % PLAN["shards"]]["positions"].append(p)
        corrected = OUT / "corrected-shards"
        for shard_data in fixed:
            dump(corrected / ("shard-%02d.json" % shard_data["shard"]), shard_data)
        dump(OUT / "repairs.json", repairs)
    aggregate(OUT / "corrected-shards")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["freeze", "validate", "build", "shard", "aggregate", "reanalyze"])
    parser.add_argument("--index", type=int)
    parser.add_argument("--binaries", type=Path, default=OUT)
    parser.add_argument("--input", type=Path, default=OUT)
    args = parser.parse_args()
    if args.mode == "freeze":
        freeze()
    elif args.mode == "validate":
        validate_corpus()
        source_guard()
    elif args.mode == "build":
        build()
    elif args.mode == "shard":
        assert args.index is not None and 0 <= args.index < PLAN["shards"]
        shard(args.index, args.binaries)
    elif args.mode == "reanalyze":
        reanalyze(args.input, args.binaries)
    else:
        aggregate(args.input)


if __name__ == "__main__":
    main()
