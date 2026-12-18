"""Verify half-weight build routing; optionally build and compare the three PGO v3 treatments."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "coach3"
sys.path.insert(0, str(SRC / "scripts"))
from build_pgo import build_configuration

assert build_configuration(False, False, False) == ("coach2-search", "pgo")
assert build_configuration(True, False, False) == ("coach3-corrhist", "pgo-corrhist")
assert build_configuration(False, True, False) == ("corrhist-nonpawn", "pgo-corrhist-nonpawn")
for pawn in [False, True]:
    for full in [False, True]:
        for pext in [False, True]:
            feature, stem = build_configuration(pawn, full, pext, True)
            assert feature == "corrhist-nonpawn-half" + (",pext" if pext else "")
            assert stem == "pgo-corrhist-nonpawn-half"
manifest = tomllib.loads((SRC / "Cargo.toml").read_text())
assert manifest["features"]["corrhist-nonpawn-half"] == ["corrhist-nonpawn"]
assert "corrhist-nonpawn-half" not in manifest["features"]["default"]
print("Half-weight build-route checks passed", flush=True)
if "--check" in sys.argv:
    sys.exit(0)

OUT = ROOT / "nonpawn-half-pack"
OUT.mkdir(exist_ok=True)
target = ROOT / ".nonpawn-half-pack-target"
env = {**os.environ, "CARGO_TARGET_DIR": str(target)}
suffix = ".exe" if os.name == "nt" else ""
jobs = (SRC / "reference-inputs/coach2-search-jobs.tsv").read_bytes()
observed = {}
for label, switch, feature, stem in [
    ("pawn", "--corrhist", "coach3-corrhist", "pgo-corrhist"),
    ("full", "--corrhist-nonpawn", "corrhist-nonpawn", "pgo-corrhist-nonpawn"),
    ("half", "--corrhist-nonpawn-half", "corrhist-nonpawn-half", "pgo-corrhist-nonpawn-half"),
]:
    subprocess.run([sys.executable, "scripts/build_pgo.py", "--cpu", "x86-64-v3", switch],
                   cwd=SRC, env=env, check=True)
    ordinary = target / ("ordinary-" + label)
    subprocess.run(["cargo", "build", "--release", "--locked", "--features", feature,
                    "--bin", "coach2-search-lab", "--target-dir", str(ordinary)], cwd=SRC, env=env, check=True)
    control = subprocess.run([str(ordinary / "release" / ("coach2-search-lab" + suffix))],
                             input=jobs, capture_output=True, check=True, timeout=1800).stdout
    optimized = subprocess.run([str(target / (stem + "-use") / "release" / ("coach2-search-lab" + suffix))],
                               input=jobs, capture_output=True, check=True, timeout=1800).stdout
    assert control == optimized, label + ": PGO byte parity failed"
    observed[label] = [json.loads(line) for line in optimized.splitlines()]
    assert len(observed[label]) == 37
    (OUT / (label + "-37.jsonl")).write_bytes(optimized)
    shutil.copy2(target / (stem + "-use") / "release" / ("coach2-uci" + suffix),
                 OUT / ("coach3-" + label + "-v3" + suffix))
    shutil.copy2(target / (stem + "-build.json"), OUT / (label + "-build.json"))
rows = [{"id": p["id"], **{label: {"nodes": observed[label][i]["nodes"],
          "leafNodes": observed[label][i]["leafNodes"], "best": observed[label][i]["best"],
          "score": observed[label][i]["score"]} for label in observed}}
         for i, p in enumerate(observed["pawn"])]
source = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, check=True,
                         capture_output=True, text=True).stdout.strip()
(OUT / "SOURCE-COMMIT.txt").write_text(source + "\n")
(OUT / "comparison.json").write_text(json.dumps({"source": source, "rows": rows}, indent=2) + "\n")
print("WEIGHT_COMPARISON " + json.dumps({"source": source, "rows": rows}), flush=True)
