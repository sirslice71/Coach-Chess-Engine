"""Check coach2-search-lab --vclock against released Coach2 virtual-clock answers.

Reference rows come from scripts/coach2_vclock_reference.mjs, which runs each
job's `go` in a fresh frozen Coach2 v2.0.0 UciSession (OpeningVariety off,
Telemetry on) with performance.now() replaced by base + nodes * msPerNode.
The Rust lab runs the same jobs on the same virtual clock. Every row must
match exactly: the info line, the Telemetry line, bestmove, the node count,
partialAdoptions and stabilityFactor. Rows pinned in
reference-inputs/coach2-draw-policy-changes.jsonl (see coach2_policy_changes.py)
must match their pinned Coach3 answer exactly instead.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

from coach2_policy_changes import DEFAULT_PATH as DEFAULT_POLICY_PATH, PolicyChanges

ID = re.compile(r"^[A-Za-z0-9_.-]{1,64}$")
FIELDS = ("lines", "nodes", "partialAdoptions", "stabilityFactor")
TIMEOUT_S = 1800


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def parse_jobs(text: str) -> list[str]:
    ids = []
    for number, raw in enumerate(text.split("\n"), 1):
        line = raw.rstrip("\r")
        if not line.strip():
            continue
        parts = line.split("\t")
        require(len(parts) == 7, f"job line {number} needs 7 tab-separated fields")
        require(bool(ID.match(parts[0])), f"bad id on job line {number}")
        require(parts[0] not in ids, f"duplicate id {parts[0]}")
        ids.append(parts[0])
    require(bool(ids), "no vclock jobs")
    return ids


def read_records(text: str, ids: list[str], source: str) -> list[dict]:
    records = [json.loads(line) for line in text.splitlines() if line.strip()]
    require([r.get("id") for r in records] == ids, f"{source} ids do not match the jobs in order")
    for record in records:
        require(all(key in record for key in FIELDS), f"{source} row {record['id']} lacks a field")
    return records


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--executable", required=True)
    parser.add_argument("--jobs", required=True)
    parser.add_argument("--reference", required=True)
    parser.add_argument("--report", required=True)
    parser.add_argument("--policy-changes", default=str(DEFAULT_POLICY_PATH),
                        help="pinned Coach3 policy rows (JSONL), or 'none' for released-only parity")
    args = parser.parse_args()
    policy = PolicyChanges("vclock", args.policy_changes)
    job_bytes = Path(args.jobs).read_bytes()
    ids = parse_jobs(job_bytes.decode("utf-8"))
    refs = read_records(Path(args.reference).read_bytes().decode("utf-8"), ids, "reference")
    done = subprocess.run(
        [args.executable, "--vclock"],
        input=job_bytes,
        capture_output=True,
        timeout=TIMEOUT_S,
        check=True,
    )
    got = read_records(done.stdout.decode("utf-8"), ids, "lab output")
    mismatches = []
    for ref, answer in zip(refs, got):
        pinned = policy.expected(ref["id"], {key: ref[key] for key in FIELDS})
        want = ref if pinned is None else {"id": ref["id"], **pinned}
        fields = [key for key in FIELDS if want[key] != answer[key]]
        if fields:
            mismatches.append({"id": ref["id"], "fields": fields, "want": want, "got": answer})
    for problem in policy.finish():
        mismatches.append({"id": "-", "fields": [], "problem": problem})
    stops = {}
    for ref in refs:
        telemetry = next((l for l in ref["lines"] if l.startswith("info string time ")), "")
        stop = telemetry.split(" stop ")[1].split()[0] if " stop " in telemetry else "-"
        stops[stop] = stops.get(stop, 0) + 1
    result = {
        "status": "PASS" if not mismatches else "FAIL",
        "rows": len(ids),
        "referenceStops": dict(sorted(stops.items())),
        "mismatches": mismatches,
        "drawPolicyRows": [item["id"] for item in policy.rows],
        "executableSha256": hashlib.sha256(Path(args.executable).read_bytes()).hexdigest(),
        "jobsSha256": hashlib.sha256(job_bytes).hexdigest(),
    }
    Path(args.report).parent.mkdir(parents=True, exist_ok=True)
    Path(args.report).write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    summary = {k: result[k] for k in ("status", "rows", "referenceStops")}
    summary["mismatches"] = len(mismatches)
    summary["drawPolicyRows"] = len(policy.rows)
    print(json.dumps(summary, indent=2))
    for item in mismatches[:5]:
        print(json.dumps(item), file=sys.stderr)
    return 0 if not mismatches else 1


if __name__ == "__main__":
    sys.exit(main())
