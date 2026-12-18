"""Bounded cloud-only correction-history diagnostics; never edits the checked-out engine."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import chess
import chess.engine

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "coach3"
OUT = ROOT / "nonpawn-followup"
OUT.mkdir(exist_ok=True)
TARGET = ROOT / ".nonpawn-followup-target"
SEARCH = "src/coach2_search/search.rs"
LAB = "src/bin/coach2-search-lab.rs"
FEATURES = {"off": "coach2-search", "pawn": "coach3-corrhist", "full": "corrhist-nonpawn"}
if "corrhist-nonpawn-half =" in (SRC / "Cargo.toml").read_text():
    FEATURES["half"] = "corrhist-nonpawn-half"
EXE = ".exe" if os.name == "nt" else ""

def run(cmd, **kw):
    return subprocess.run(cmd, check=True, **kw)

def build(source, name, feature):
    dest = TARGET / name
    run(["cargo", "build", "--release", "--locked", "--manifest-path", str(source / "Cargo.toml"),
         "--features", feature, "--bin", "coach2-search-lab", "--target-dir", str(dest)])
    return dest / "release" / ("coach2-search-lab" + EXE)

def execute(exe, job):
    done = run([str(exe)], input=(job + "\n").encode(), capture_output=True, timeout=1800)
    rows = [json.loads(x) for x in done.stdout.splitlines()]
    assert len(rows) == 1
    traces = [json.loads(x[5:]) for x in done.stderr.decode().splitlines() if x.startswith("DIAG ")]
    return rows[0], traces, done.stdout

def board_for(fields):
    b = chess.Board() if fields[1] == "startpos" else chess.Board(fields[1])
    for u in fields[2].split():
        b.push_uci(u)
    return b

def validate(row, b):
    assert row["best"] is None or chess.Move.from_uci(row["best"]) in b.legal_moves
    pv = b.copy()
    for u in row["pv"]:
        pv.push_uci(u)
    return {"pvCheckmate": pv.is_checkmate(), "pvPlies": len(row["pv"]),
            "terminalFen": pv.fen(), "scoreMate": abs(row["score"]) >= 90000}

def save(name, data):
    (OUT / name).write_text(json.dumps(data, indent=2) + "\n")

# Add counters only to an isolated, discarded copy; output must match the real binary.
scratch = ROOT / ".nonpawn-instrumented"
shutil.copytree(SRC, scratch, ignore=shutil.ignore_patterns("target", "artifacts", ".git"), dirs_exist_ok=True)
path = scratch / SEARCH
text = path.read_text()
start = text.index("    fn corrected(&self, raw: i32) -> i32 {")
end = text.index("\n    fn has_repetition_history", start)
old = text[start:end]
body_start = old.index("{") + 1
new = old[:body_start] + "\n        let value = (|| {" + old[body_start:old.rfind("}")] + """
        })();
        diag_record(raw, value);
        value
    }
"""
text = text[:start] + new + text[end:]
text += """
static DIAG: [std::sync::atomic::AtomicU64; 6] = [
    const { std::sync::atomic::AtomicU64::new(0) }; 6
];
fn diag_record(raw: i32, value: i32) {
    use std::sync::atomic::Ordering::Relaxed;
    DIAG[0].fetch_add(1, Relaxed);
    DIAG[1].fetch_max(u64::from(raw.unsigned_abs()), Relaxed);
    DIAG[2].fetch_max(u64::from(value.unsigned_abs()), Relaxed);
    DIAG[3].fetch_max(u64::from((value - raw).unsigned_abs()), Relaxed);
    DIAG[4].fetch_add(u64::from(raw.unsigned_abs() >= 89808), Relaxed);
    DIAG[5].fetch_add(u64::from((raw.unsigned_abs() >= 90000) != (value.unsigned_abs() >= 90000)), Relaxed);
}
pub fn diagnostic_take() -> [u64; 6] {
    DIAG.each_ref().map(|v| v.swap(0, std::sync::atomic::Ordering::Relaxed))
}
"""
path.write_text(text)
path = scratch / LAB
text = path.read_text().replace("        let s = r.stats;", """        let counts = coach_engine::coach2_search::search::diagnostic_take();
        eprintln!("DIAG {:?}", counts);
        let s = r.stats;""")
path.write_text(text)

baseline_source = ROOT / ".nonpawn-frozen" / "coach3"
baseline_bins = {n: build(baseline_source, "frozen-" + n, FEATURES[n]) for n in ["off", "pawn"]}
bins = {n: build(SRC, n, f) for n, f in FEATURES.items()}
instrumented = {n: build(scratch, "instrumented-" + n, f) for n, f in FEATURES.items()}
jobs = [l.split("\t") for l in (SRC / "reference-inputs/coach2-search-jobs.tsv").read_text().splitlines() if l.strip()]
sentinel = next(j for j in jobs if j[0] == "hist-g11_20")
results = {"features": FEATURES, "source": run(["git", "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip(),
           "sentinelFen": board_for(sentinel).fen(), "traceFields": ["staticCalls", "maxAbsRaw", "maxAbsCorrected",
             "maxAbsDelta", "nearBandCalls", "bandCrossings"], "sentinel": [], "corpus": {}, "mates": []}
for depth in range(6, 13):
    job = "\t".join([sentinel[0] + "-d" + str(depth), sentinel[1], sentinel[2], str(depth)])
    for n in FEATURES:
        row, _, raw = execute(bins[n], job)
        traced, counters, traced_raw = execute(instrumented[n], job)
        assert traced_raw == raw, (n, depth, "instrumentation changed outputs")
        item = {"variant": n, "requestedDepth": depth, **row,
                **validate(row, board_for(sentinel)), "staticTrace": counters}
        results["sentinel"].append(item)
        print("SENTINEL " + json.dumps(item), flush=True)
        save("results.json", results)
for n in FEATURES:
    completed = run([str(bins[n])], input=("\n".join("\t".join(j) for j in jobs) + "\n").encode(),
                    capture_output=True, timeout=1800)
    if n in baseline_bins:
        frozen = run([str(baseline_bins[n])], input=("\n".join("\t".join(j) for j in jobs) + "\n").encode(),
                     capture_output=True, timeout=1800)
        assert frozen.stdout == completed.stdout, n + " frozen byte parity failed"
    rows = [json.loads(l) for l in completed.stdout.splitlines()]
    assert len(rows) == 37
    for row, fields in zip(rows, jobs):
        validate(row, board_for(fields))
    results["corpus"][n] = rows
    (OUT / (n + "-37.jsonl")).write_bytes(completed.stdout)
save("results.json", results)

# Causal ablations in disposable copies only. No production pruning policy is changed.
results["ablations"] = []
original_search = (SRC / SEARCH).read_text()
for label, before, after in [
    ("no-q-correction", "let stand_pat = self.corrected(raw);", "let stand_pat = raw;"),
    ("no-main-correction", "static_eval = Some(self.corrected(raw));", "static_eval = Some(raw);"),
    ("no-razor", "&& depth <= RAZOR_MAX_DEPTH", "&& depth <= -1"),
    ("no-rfp", "&& depth == REVERSE_FUTILITY_DEPTH", "&& depth == -1"),
    ("no-see", "if is_root\n            || in_check", "if true\n            || is_root\n            || in_check"),
]:
    ab = ROOT / (".nonpawn-ablation-" + label)
    shutil.copytree(SRC, ab, ignore=shutil.ignore_patterns("target", "artifacts", ".git"), dirs_exist_ok=True)
    assert before in original_search, label
    (ab / SEARCH).write_text(original_search.replace(before, after))
    exe = build(ab, label, FEATURES["full"])
    row, _, _ = execute(exe, "\t".join([label, sentinel[1], sentinel[2], "6"]))
    item = {"ablation": label, **row, **validate(row, board_for(sentinel))}
    results["ablations"].append(item)
    print("ABLATION " + json.dumps(item), flush=True)
    save("results.json", results)

# Select two independent KQK positions per mate length, deterministically.
# Stockfish supplies the oracle, not any Coach treatment. Require stable exact
# mate scores at two deeper searches and a legally replayed checkmating PV.
oracle = chess.engine.SimpleEngine.popen_uci("/usr/games/stockfish")
oracle.configure({"Threads": 1, "Hash": 32})
results["oracle"] = oracle.id
fixtures = json.loads((SRC / "reference-inputs/nonpawn-mate-fixtures.json").read_text())["fixtures"]
for f in fixtures:
    b = chess.Board(f["fen"])
    assert b.is_valid() and not b.is_game_over()
    for depth in [20, 24]:
        oracle.configure({"Clear Hash": None})
        info = oracle.analyse(b, chess.engine.Limit(depth=depth))
        assert info["score"].pov(b.turn).mate() == f["mateIn"], (f, info)
    end = b.copy()
    for u in f["oraclePv"]:
        end.push_uci(u)
    assert end.is_checkmate()
save("mate-fixtures.json", {"oracle": oracle.id, "fixtures": fixtures})
sb = board_for(sentinel)
oracle.configure({"Clear Hash": None})
si = oracle.analyse(sb, chess.engine.Limit(depth=24))
results["sentinelOracle"] = {"id": oracle.id, "mate": si["score"].pov(sb.turn).mate(),
                           "score": str(si["score"].pov(sb.turn)), "pv": [m.uci() for m in si["pv"]]}
print("SENTINEL_ORACLE " + json.dumps(results["sentinelOracle"]), flush=True)
assert len(fixtures) == 10
for f in fixtures:
    item = {**f, "variants": {}}
    for n in FEATURES:
        rows = []
        first = None
        first_complete = None
        for depth in range(1, 13):
            job = "\t".join([f["id"] + "-d" + str(depth), f["fen"], "", str(depth)])
            row, _, _ = execute(bins[n], job)
            validity = validate(row, chess.Board(f["fen"]))
            rows.append({**row, **validity, "requestedDepth": depth})
            if row["score"] >= 90000:
                if first is None:
                    first = depth
                if validity["pvCheckmate"]:
                    first_complete = depth
                    break
        reference = None
        if first is not None:
            detected = next(r for r in rows if r["score"] >= 90000)
            forced = oracle.analyse(chess.Board(f["fen"]), chess.engine.Limit(depth=24),
                                    root_moves=[chess.Move.from_uci(detected["best"])])
            reference = forced["score"].pov(chess.WHITE).mate()
        item["variants"][n] = {"firstMateDepth": first, "firstCompletePvDepth": first_complete,
                              "oracleMateForFirstSelectedMove": reference, "rows": rows}
    baseline = item["variants"]["off"]["firstMateDepth"]
    item["sameOrEarlier"] = {n: baseline is not None and v["firstMateDepth"] is not None
                            and v["firstMateDepth"] <= baseline for n, v in item["variants"].items()}
    results["mates"].append(item)
    print("MATE_RESULT " + json.dumps(item), flush=True)
    save("results.json", results)
oracle.quit()
save("summary.json", {"source": results["source"], "oracle": results["oracle"], "sentinelFen": results["sentinelFen"], "sentinelOracle": results["sentinelOracle"],
     "sentinel": [{k: v for k, v in r.items() if k != "root"} for r in results["sentinel"]],
     "mates": [{k: v for k, v in r.items() if k != "variants"} | {"variants": {n: {k: v for k, v in data.items() if k != "rows"} for n, data in r["variants"].items()}} for r in results["mates"]],
     "ablations": [{k: v for k, v in r.items() if k != "root"} for r in results["ablations"]],
     "corpusTotals": {n: {"nodes": sum(r["nodes"] for r in rows), "leafNodes": sum(r["leafNodes"] for r in rows),
                        "changedFromPawn": sum(a["best"] != b["best"] for a, b in zip(results["corpus"]["pawn"], rows))}
                      for n, rows in results["corpus"].items()}})
print("FOLLOWUP_SUMMARY " + (OUT / "summary.json").read_text().replace("\n", ""), flush=True)
