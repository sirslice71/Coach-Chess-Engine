"""Inventory draw-policy differences without weakening any existing parity gate."""
import json
import subprocess
from pathlib import Path
import verify_coach2_uci as uci

OUT = Path("artifacts/coach2-search-cloud")
BIN = Path("artifacts/coach2-port-cloud/binaries").resolve()


def run_lab(jobs, flag=()):
    result = subprocess.run([str(BIN / "coach2-search-lab.exe"), *flag],
                            input=Path(jobs).read_bytes(), capture_output=True,
                            check=True, timeout=1800)
    return [json.loads(line) for line in result.stdout.decode().splitlines() if line.strip()]


def inventory(name, jobs, reference, flag=()):
    refs = [json.loads(line) for line in (OUT / reference).read_text().splitlines() if line.strip()]
    got = run_lab(jobs, flag)
    assert len(got) == len(refs)
    differences = []
    for old, new in zip(refs, got):
        assert old["id"] == new["id"]
        fields = [key for key in old if old[key] != new.get(key)]
        if fields:
            differences.append({"id": old["id"], "fields": fields, "released": old, "candidate": new})
    (OUT / (name + "-draw-differences.json")).write_text(
        json.dumps({"rows": len(refs), "differences": differences}, indent=2) + "\n")
    print(json.dumps({"details": differences}), flush=True)
    print(json.dumps({"suite": name, "rows": len(refs),
                      "differences": [{"id": d["id"], "fields": d["fields"]} for d in differences]}), flush=True)


inventory("search", "reference-inputs/coach2-search-jobs.tsv", "reference.jsonl")
inventory("vclock", "reference-inputs/coach2-vclock-jobs.tsv", "vclock-reference.jsonl", ("--vclock",))
rows = uci.parse_script(Path("reference-inputs/coach2-uci-script.tsv").read_text())
refs = uci.read_reference((OUT / "uci-reference.jsonl").read_text(), rows)
observations = []
original = uci.compare


def record(row, ref, got):
    problem = original(row, ref, got)
    if problem:
        observations.append({"id": row["id"], "command": row["command"],
                             "releasedOrExistingPolicy": ref["lines"], "candidate": got,
                             "problem": problem})
    return problem


uci.compare = record
report = uci.verify(str(BIN / "coach2-uci.exe"), rows, refs)
report["observations"] = observations
(OUT / "uci-draw-differences.json").write_text(json.dumps(report, indent=2) + "\n")
print(json.dumps({"suite": "uci", "rows": report["rows"], "differences": report["mismatches"],
                  "existingRefusedPositionPolicyRows": len(report["policyRows"])}), flush=True)
print("REPORT ONLY: strict parity gates remain unchanged; differences are not acceptance.", flush=True)
