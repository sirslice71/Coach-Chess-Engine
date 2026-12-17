"""Compare the isolated Rust coach2-search port with released Coach2 search observations.

The reference rows come from scripts/coach2_search_reference.mjs run against the
frozen Coach2 v2.0.0 checkout. Every observed field must match exactly: best
move, score, completed depth, node, leaf and cutoff counts, PV, every root move
score and bound, stop reason and the pruning counters. Rows pinned in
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

FIELDS = ("id", "best", "score", "depth", "nodes", "leafNodes", "cutoffs", "pv", "root", "stop", "stats")
STATS = ("nullCutoffs", "lmr", "see", "lmp", "rfp", "se", "qtt", "asp")
MOVE = re.compile(r"^[a-h][1-8][a-h][1-8][nbrq]?$")
ID = re.compile(r"^[A-Za-z0-9_.-]{1,64}$")
MAX_DEPTH = 10


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def parse_jobs(text: str) -> list[dict]:
    jobs, seen = [], set()
    for number, line in enumerate(text.split("\n"), 1):
        if not line.strip():
            continue
        parts = line.rstrip("\r").split("\t")
        require(len(parts) == 4, f"job line {number} needs 4 tab-separated fields")
        job_id, fen, moves, depth = parts
        require(bool(ID.match(job_id)), f"bad job id on line {number}")
        require(job_id not in seen, f"duplicate job id {job_id}")
        seen.add(job_id)
        require(fen == "startpos" or len(fen.split(" ")) == 6, f"bad FEN for {job_id}")
        moves = [m for m in moves.split(" ") if m]
        require(all(MOVE.match(m) for m in moves), f"bad move list for {job_id}")
        require(bool(re.match(r"^[1-9][0-9]?$", depth)) and 1 <= int(depth) <= MAX_DEPTH, f"bad depth for {job_id}")
        jobs.append({"id": job_id, "depth": int(depth)})
    require(bool(jobs), "no jobs")
    return jobs


def is_int(value) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def check_row(row: dict, job: dict) -> None:
    """Shape and internal consistency of one observation, reference or Rust."""
    require(isinstance(row, dict) and tuple(row) == FIELDS, f"{job['id']}: unexpected fields")
    require(row["id"] == job["id"], f"{job['id']}: row order or id differs")
    require(row["best"] is None or MOVE.match(row["best"]), f"{job['id']}: bad best move")
    for key in ("score", "depth", "nodes", "leafNodes", "cutoffs"):
        require(is_int(row[key]), f"{job['id']}: {key} is not an integer")
    require(row["depth"] == job["depth"], f"{job['id']}: fixed-depth search did not complete the requested depth")
    require(all(isinstance(m, str) and MOVE.match(m) for m in row["pv"]), f"{job['id']}: bad PV")
    require(row["best"] is None or (row["pv"] and row["pv"][0] == row["best"]), f"{job['id']}: PV does not start with the best move")
    for entry in row["root"]:
        require(isinstance(entry, list) and len(entry) == 3 and MOVE.match(entry[0]) and is_int(entry[1])
                and entry[2] in ("exact", "lower", "upper", None), f"{job['id']}: bad root row")
    roots = [entry[0] for entry in row["root"]]
    require(len(roots) == len(set(roots)), f"{job['id']}: duplicate root move")
    require(row["best"] is None or row["best"] in roots, f"{job['id']}: best move missing from root rows")
    require(isinstance(row["stop"], str), f"{job['id']}: bad stop reason")
    require(isinstance(row["stats"], dict) and tuple(row["stats"]) == STATS
            and all(is_int(row["stats"][k]) and row["stats"][k] >= 0 for k in STATS), f"{job['id']}: bad stats")


def compare(rust: dict, reference: dict) -> None:
    diffs = [key for key in FIELDS if rust[key] != reference[key]]
    if diffs:
        detail = {key: {"rust": rust[key], "coach2": reference[key]} for key in diffs}
        raise ValueError(f"{reference['id']}: differs in {', '.join(diffs)}: {json.dumps(detail)[:1500]}")


def coverage(rows: list[dict]) -> dict:
    """Every ported heuristic must be exercised by the fixed job set."""
    totals = {key: sum(row["stats"][key] for row in rows) for key in STATS}
    for key in STATS:
        require(totals[key] > 0, f"job set no longer exercises {key}")
    return totals


def parse_rows(text: str) -> list[dict]:
    return [json.loads(line) for line in text.splitlines() if line.strip()]


def validate(executable: Path, jobs_path: Path, reference_path: Path,
             policy_path: Path | str | None = DEFAULT_POLICY_PATH) -> dict:
    jobs_text = jobs_path.read_text(encoding="utf-8")
    jobs = parse_jobs(jobs_text)
    reference = parse_rows(reference_path.read_text(encoding="utf-8"))
    require(len(reference) == len(jobs), "reference row count differs from the job count")
    for row, job in zip(reference, jobs):
        check_row(row, job)
    totals = coverage(reference)
    before = hashlib.sha256(executable.read_bytes()).hexdigest()
    # Bytes, not text mode, so Windows newline translation cannot alter the jobs.
    result = subprocess.run([str(executable)], input=jobs_text.encode("utf-8"), capture_output=True, check=False, timeout=1800)
    require(result.returncode == 0, f"coach2-search-lab failed: {result.stderr.decode('utf-8', 'replace')[-2000:]}")
    require(hashlib.sha256(executable.read_bytes()).hexdigest() == before, "executable changed during the run")
    rust = parse_rows(result.stdout.decode("utf-8"))
    require(len(rust) == len(jobs), "Rust row count differs from the job count")
    policy = PolicyChanges("search", policy_path)
    for row, job, want in zip(rust, jobs, reference):
        check_row(row, job)
        pinned = policy.expected(want["id"], {key: want[key] for key in FIELDS})
        compare(row, want if pinned is None else pinned)
    problems = policy.finish()
    require(not problems, "; ".join(problems))
    return {"status": "PASS", "rows": len(jobs), "nodes": sum(r["nodes"] for r in reference),
            "drawPolicyRows": [item["id"] for item in policy.rows],
            "stats": totals, "executableSha256": before,
            "jobsSha256": hashlib.sha256(jobs_text.encode("utf-8")).hexdigest()}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--jobs", type=Path, required=True)
    parser.add_argument("--reference", type=Path, required=True)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--policy-changes", default=str(DEFAULT_POLICY_PATH),
                        help="pinned Coach3 policy rows (JSONL), or 'none' for released-only parity")
    args = parser.parse_args()
    try:
        report = validate(args.executable, args.jobs, args.reference, args.policy_changes)
    except ValueError as error:
        print(f"FAIL: {error}", file=sys.stderr)
        return 1
    text = json.dumps(report, indent=2, sort_keys=True)
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(text + "\n", encoding="utf-8")
    print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
