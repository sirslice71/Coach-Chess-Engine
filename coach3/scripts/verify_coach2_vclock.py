"""Check coach2-search-lab --vclock against released virtual-clock fixture rows.

The rows are JSON lines with id, fen, moves, go, msPerNode, hashMB and
expect {lines, nodes, partialAdoptions, stabilityFactor}, recorded from the
frozen Coach2 v2.0.0 UciSession with performance.now() replaced by
goBase + nodes * msPerNode (Telemetry on, OpeningVariety off, a fresh
session per row). The recording harness numbered its runs from 1 and set
goBase = 1e7 * run, which is 1e7 * (row index + 1) in file order; the base
enters the floating-point deadline arithmetic, so it is passed through.
Every row must match exactly.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

TIMEOUT_S = 1800


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--executable", required=True)
    parser.add_argument("--rows", required=True)
    parser.add_argument("--report", required=True)
    args = parser.parse_args()
    row_bytes = Path(args.rows).read_bytes()
    rows = [json.loads(line) for line in row_bytes.decode("utf-8").splitlines() if line.strip()]
    jobs = []
    for index, row in enumerate(rows):
        fields = [
            f"v{index:04d}",
            row["fen"],
            " ".join(row["moves"]),
            row["go"],
            repr(float(row["msPerNode"])),
            repr(1e7 * (index + 1)),
            str(int(row["hashMB"])),
        ]
        if any("\t" in f or "\n" in f for f in fields):
            raise ValueError(f"row {index}: tab or newline in a field")
        jobs.append("\t".join(fields))
    done = subprocess.run(
        [args.executable, "--vclock"],
        input="\n".join(jobs) + "\n",
        capture_output=True,
        text=True,
        timeout=TIMEOUT_S,
        check=True,
    )
    got = [json.loads(line) for line in done.stdout.splitlines() if line.strip()]
    if len(got) != len(rows):
        raise ValueError(f"{len(got)} answers for {len(rows)} rows")
    mismatches = []
    for index, (row, answer) in enumerate(zip(rows, got)):
        want = row["expect"]
        fields = [
            key
            for key in ("lines", "nodes", "partialAdoptions", "stabilityFactor")
            if want.get(key) != answer.get(key)
        ]
        if fields:
            mismatches.append({"row": index, "id": row["id"], "fields": fields, "want": want, "got": answer})
    result = {
        "status": "PASS" if not mismatches else "FAIL",
        "rows": len(rows),
        "mismatches": mismatches,
        "executableSha256": hashlib.sha256(Path(args.executable).read_bytes()).hexdigest(),
        "rowsSha256": hashlib.sha256(row_bytes).hexdigest(),
    }
    Path(args.report).parent.mkdir(parents=True, exist_ok=True)
    Path(args.report).write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps({"status": result["status"], "rows": len(rows), "mismatches": len(mismatches)}))
    for item in mismatches[:5]:
        print(json.dumps(item), file=sys.stderr)
    return 0 if not mismatches else 1


if __name__ == "__main__":
    sys.exit(main())
