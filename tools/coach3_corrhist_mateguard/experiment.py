"""Fixed, opt-in pawn correction guard experiment. No match or default promotion."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import time

import chess
from mate_method import measure, compare, replay

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SRC = ROOT / "coach3"
OUT = ROOT / "mateguard-artifacts"
PLAN = json.loads((HERE / "plan.json").read_text())
sys.path.insert(0, str(SRC / "scripts"))
from verify_coach2_uci import parse_script
from verify_coach2_search import parse_jobs, check_row

VARIANTS = PLAN["features"]


def dump(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def call(command, **kwargs):
    return subprocess.run(command, check=True, **kwargs)


def source():
    return call(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()


def fixtures():
    path = HERE / "fixtures.json"
    assert digest(path) == PLAN["expectedFixtureSha256"]
    data = json.loads(path.read_text())
    assert len(data["fixtures"]) == 100
    return data["fixtures"]


def run(exe, data, switch=(), timeout=1800):
    return call([str(exe), *switch], input=data, capture_output=True, timeout=timeout).stdout


def build():
    fixtures()
    target = ROOT / ".mateguard-target"
    OUT.mkdir(exist_ok=True)
    records = {}
    variants = [("base-off", ROOT / ".release-base" / "coach3", VARIANTS["off"]),
                ("base-pawn", ROOT / ".release-base" / "coach3", VARIANTS["pawn"])]
    variants += [(label, SRC, feat) for label, feat in VARIANTS.items()]
    for label, crate, features in variants:
        dest = target / label
        built = subprocess.run(["cargo", "build", "--release", "--locked", "--no-default-features", "--features", features,
              "--bin", "coach2-search-lab", "--bin", "coach2-uci", "--target-dir", str(dest),
              "--message-format=json"], cwd=crate, capture_output=True, text=True)
        print(built.stderr, flush=True)
        built.check_returncode()
        artifacts = [json.loads(line) for line in built.stdout.splitlines() if line.startswith("{")]
        for suffix, binary in [("lab", "coach2-search-lab"), ("uci", "coach2-uci")]:
            shutil.copy2(dest / "release" / binary, OUT / (label + "-" + suffix))
        if label in ["base-off", "base-pawn", "off", "pawn"]:
            libs = [Path(name) for item in artifacts if item.get("reason") == "compiler-artifact"
                    and item["target"]["name"] == "coach_engine"
                    for name in item["filenames"] if name.endswith(".rlib")]
            assert len(libs) == 1, artifacts
            dependency_dirs = sorted({str(Path(name).parent) for item in artifacts
                                      if item.get("reason") == "compiler-artifact"
                                      for name in item["filenames"] if name.endswith((".rlib", ".rmeta"))})
            call(["rustc", "--edition=2021", "-C", "opt-level=3", "-C", "target-cpu=x86-64-v3",
                  str(HERE / "uci_virtual.rs"), "--extern", "coach_engine=" + str(libs[0]),
                  *[arg for directory in dependency_dirs for arg in ["-L", "dependency=" + directory]],
                  "-o", str(OUT / (label + "-virtual"))])
        records[label] = {"features": features, "labSha256": digest(OUT / (label + "-lab"))}
    dump(OUT / "build.json", {"source": source(), "base": PLAN["baseCommit"], "cpu": PLAN["cpu"],
         "hashMB": 32, "fixturesSha256": digest(HERE / "fixtures.json"), "variants": records})


def binaries(path):
    meta = json.loads((path / "build.json").read_text())
    assert meta["source"] == source()
    assert meta["base"] == PLAN["baseCommit"]
    assert meta["fixturesSha256"] == digest(HERE / "fixtures.json")
    for label, data in meta["variants"].items():
        assert digest(path / (label + "-lab")) == data["labSha256"]
    for p in path.iterdir():
        if p.is_file() and p.suffix != ".json":
            p.chmod(0o755)
    return meta


def validate(row, fields):
    board = chess.Board() if fields[1] == "startpos" else chess.Board(fields[1])
    for move in fields[2].split():
        board.push_uci(move)
    assert row["best"] is None or chess.Move.from_uci(row["best"]) in board.legal_moves
    replay(board.fen(), row["pv"])
    for root in row["root"]:
        assert chess.Move.from_uci(root[0]) in board.legal_moves


def diagnostic(path):
    meta = binaries(path)
    search_file = SRC / "reference-inputs/coach2-search-jobs.tsv"
    job_data = search_file.read_bytes()
    lines = [l.split("\t") for l in job_data.decode().splitlines() if l.strip()]
    jobs = parse_jobs(job_data.decode())
    outputs = {}
    for label in meta["variants"]:
        data = run(path / (label + "-lab"), job_data)
        outputs[label] = data
        rows = [json.loads(l) for l in data.splitlines()]
        assert len(rows) == 37
        for row, fields, job in zip(rows, lines, jobs):
            check_row(row, job)
            validate(row, fields)
        (OUT / (label + "-37.jsonl")).write_bytes(data)
    parity = {"searchRows": 37, "clockRows": 0, "virtualClockRows": 0, "uciRows": 0}
    for label in ["off", "pawn"]:
        assert outputs[label] == outputs["base-" + label], label + ": disabled search mismatch"
        for name, switch, key in [("coach2-clock-jobs.tsv", "--clock", "clockRows"),
                                   ("coach2-vclock-jobs.tsv", "--vclock", "virtualClockRows")]:
            data = (SRC / "reference-inputs" / name).read_bytes()
            baseline = run(path / ("base-" + label + "-lab"), data, (switch,))
            got = run(path / (label + "-lab"), data, (switch,))
            assert got == baseline, (label, name, "disabled byte mismatch")
            parity[key] = len(got.splitlines())
        script = parse_script((SRC / "reference-inputs/coach2-uci-script.tsv").read_text())
        stream = "".join(r["session"] + "\t" + r["id"] + "\t" + r["command"] + "\n" for r in script).encode()
        before = run(path / ("base-" + label + "-virtual"), stream)
        after = run(path / (label + "-virtual"), stream)
        assert before == after, label + ": disabled UCI responses differ"
        parity["uciRows"] = len(script)
    parity["byteIdentical"] = True
    parity["uciClock"] = "Public UciSession virtual clock, base 0ms + nodes*0.1ms; same 327 commands/sessions/options, no wall-clock nondeterminism."
    data = {label: [json.loads(l) for l in value.splitlines()] for label, value in outputs.items() if label in VARIANTS}
    effects = {}
    for label in ["g1", "g2", "g3"]:
        changes = []
        for before, after in zip(data["pawn"], data[label]):
            if before["best"] != after["best"] or abs(before["score"] - after["score"]) > 300:
                changes.append({"id": before["id"], "pawn": before, "guard": after,
                                "scoreDeltaWhite": after["score"] - before["score"],
                                "changedMove": before["best"] != after["best"],
                                "mateClassChanged": (abs(before["score"]) >= 90000) != (abs(after["score"]) >= 90000)})
        effects[label] = changes
    sentinel = next(fields for fields in lines if fields[0] == "hist-g11_20")
    sweep = []
    for depth in range(6, 13):
        job = "\t".join(["sentinel-d" + str(depth), sentinel[1], sentinel[2], str(depth)]) + "\n"
        for label in VARIANTS:
            row = json.loads(run(path / (label + "-lab"), job.encode()))
            validate(row, sentinel)
            sweep.append({"variant": label, "requestedDepth": depth, **row})
    result = {"source": source(), "parity": parity, "effects": effects,
              "sentinel": sweep, "corpus": data, "build": meta}
    dump(OUT / "diagnostic.json", result)
    print("GUARD_DIAGNOSTIC " + json.dumps({k: v for k, v in result.items() if k != "corpus"}), flush=True)
    for i in range(37):
        print("GUARD_ROW " + json.dumps({"id": data["pawn"][i]["id"], "variants":
              {n: {k: v for k, v in data[n][i].items() if k != "root"} for n in VARIANTS}}), flush=True)


def shard(index, path):
    meta = binaries(path)
    result = {"index": index, "source": source(), "fixturesSha256": meta["fixturesSha256"], "positions": []}
    output = OUT / ("mates-%02d.json" % index)
    for i, fixture in enumerate(fixtures()):
        if i % PLAN["shards"] != index:
            continue
        item = {**fixture, "variants": {}}
        for label in VARIANTS:
            item["variants"][label] = measure(path / (label + "-lab"), fixture, PLAN["timeoutSeconds"])
        result["positions"].append(item)
        dump(output, result)
        print("MATE_PROGRESS " + json.dumps({"id": item["id"], "variants":
              {n: {k: v for k, v in x.items() if k != "rows"} for n, x in item["variants"].items()}}), flush=True)


def speed(path):
    binaries(path)
    lines = [l.split("\t") for l in (SRC / "reference-inputs/coach2-search-jobs.tsv").read_text().splitlines() if l.strip()]
    jobs = []
    for name in PLAN["speed"]["ids"]:
        fields = next(row for row in lines if row[0] == name)
        jobs.append([fields[0], fields[1], fields[2], str(PLAN["speed"]["depth"])])
    data = ("\n".join("\t".join(fields) for fields in jobs) + "\n").encode()
    expected = {}
    for label in ["pawn", "g1", "g2", "g3"]:
        expected[label] = run(path / (label + "-lab"), data)
    records = []
    for guard in ["g1", "g2", "g3"]:
        for repeat in range(4):
            order = ["pawn", guard] if repeat % 2 == 0 else [guard, "pawn"]
            timings = {}
            for label in order:
                start = time.perf_counter()
                value = run(path / (label + "-lab"), data)
                elapsed = time.perf_counter() - start
                assert value == expected[label], "non-repeatable search output"
                rows = [json.loads(l) for l in value.splitlines()]
                for row, fields in zip(rows, jobs):
                    validate(row, fields)
                timings[label] = {"seconds": elapsed, "nodes": sum(r["nodes"] for r in rows),
                                  "leafNodes": sum(r["leafNodes"] for r in rows),
                                  "completedDepths": {r["id"]: r["depth"] for r in rows}}
            records.append({"guard": guard, "repeat": repeat + 1, "order": order, "timings": timings,
                            "pawnOverGuard": timings["pawn"]["seconds"] / timings[guard]["seconds"]})
            dump(OUT / "speed.json", {"depth": 11, "jobs": jobs, "records": records})
    result = {"source": source(), "depth": 11, "ids": PLAN["speed"]["ids"], "records": records,
              "medianPawnOverGuard": {g: statistics.median(r["pawnOverGuard"] for r in records if r["guard"] == g)
                                      for g in ["g1", "g2", "g3"]},
              "warning": "Four descriptive alternating corpus repeats; not a confidence interval, NPS claim or strength result. Algorithmic node counts may differ."}
    dump(OUT / "speed.json", result)
    print("GUARD_SPEED " + json.dumps(result), flush=True)


def aggregate(input_dir):
    parts = [json.loads(p.read_text()) for p in sorted(input_dir.glob("mates-*.json"))]
    assert sorted(p["index"] for p in parts) == list(range(PLAN["shards"]))
    assert all(p["source"] == source() and p["fixturesSha256"] == digest(HERE / "fixtures.json") for p in parts)
    positions = [r for part in parts for r in part["positions"]]
    assert len(positions) == 100
    assert {p["id"] for p in positions} == {p["id"] for p in fixtures()}
    incomplete = [{"id": p["id"], "variant": n, "last": v["rows"][-1]}
                  for p in positions for n, v in p["variants"].items() if not v["completeMeasurement"]]
    original = json.loads((HERE / "original_delays.json").read_text())["rows"]
    counts = {}
    candidates = {}
    for label in ["pawn", "g1", "g2", "g3"]:
        metrics = {}
        for metric in ["firstMateDepth", "firstCompletePvDepth"]:
            metrics[metric] = dict(Counter(compare(p["variants"]["off"][metric], p["variants"][label][metric]) for p in positions))
        counts[label] = metrics
        if label != "pawn":
            new = {}
            remaining = {}
            for metric in ["firstMateDepth", "firstCompletePvDepth"]:
                remaining[metric] = [p["id"] for p in positions
                                     if compare(p["variants"]["off"][metric], p["variants"][label][metric]) == "later"]
                new[metric] = [p["id"] for p in positions
                              if compare(p["variants"]["off"][metric], p["variants"]["pawn"][metric]) != "later"
                              and compare(p["variants"]["off"][metric], p["variants"][label][metric]) == "later"]
            missing = {metric: [p["id"] for p in positions if p["variants"][label][metric] is None]
                       for metric in ["firstMateDepth", "firstCompletePvDepth"]}
            old_ids = {p["id"] for p in original}
            worsened = [p["id"] for p in positions if p["id"] in old_ids and
                        (p["variants"][label]["firstCompletePvDepth"] is None or
                         (p["variants"]["pawn"]["firstCompletePvDepth"] is not None and p["variants"][label]["firstCompletePvDepth"] > p["variants"]["pawn"]["firstCompletePvDepth"]))]
            candidates[label] = {"remainingDelays": remaining, "newDelays": new, "missing": missing,
                                  "originalRowsWorseThanPawn": worsened,
                                  "passesNoDelayCriterion": not any(remaining.values()) and not any(missing.values())
                                  and not worsened and not incomplete}
    result = {"source": source(), "base": PLAN["baseCommit"], "fixtureSha256": digest(HERE / "fixtures.json"),
              "counts": counts, "candidates": candidates, "incomplete": incomplete, "positions": positions,
              "originalDelayedIds": [r["id"] for r in original]}
    dump(OUT / "mates.json", result)
    compact = {k: v for k, v in result.items() if k != "positions"}
    compact["positions"] = [{k: v for k, v in p.items() if k not in ["oracle", "variants"]} |
        {"variants": {n: {k: v for k, v in x.items() if k != "rows"} for n, x in p["variants"].items()}} for p in positions]
    dump(OUT / "mate-summary.json", compact)
    print("GUARD_MATES " + json.dumps(compact), flush=True)
    for p in positions:
        print("GUARD_MATE_DETAIL " + json.dumps({"id": p["id"], "variants": p["variants"]}), flush=True)
    assert not incomplete, "Timeouts are not misses through depth 16"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["build", "diagnostic", "shard", "speed", "aggregate"])
    parser.add_argument("--binaries", type=Path, default=OUT)
    parser.add_argument("--input", type=Path, default=OUT)
    parser.add_argument("--index", type=int)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True)
    if args.mode == "build":
        build()
    elif args.mode == "diagnostic":
        diagnostic(args.binaries)
    elif args.mode == "shard":
        shard(args.index, args.binaries)
    elif args.mode == "speed":
        speed(args.binaries)
    else:
        aggregate(args.input)


if __name__ == "__main__":
    main()
