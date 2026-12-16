"""Compare the Rust coach2-search clock policy with released Coach2 `go` handling.

Reference rows come from scripts/coach2_clock_reference.mjs, which drives the
frozen Coach2 v2.0.0 UciSession with its search replaced by a recorder. Every
field must match exactly, except deadline offsets the reference can only
observe through performance.now(): clock-mode offsets within 1e-6 ms and the
movetime hard deadline (two clock reads in the released code) within 1 ms.
"""
from __future__ import annotations
import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

FIELDS = ("id", "plan", "depth", "alloc", "hard", "soft", "gateMin", "gateMinStop", "mateInOne",
          "fullmove", "material", "inCheck", "legal", "captures", "multiplier", "startClock")
PLANS = ("clock", "depth", "depth1", "movetime", "none", "unsupported")
ID = re.compile(r"^[A-Za-z0-9_.-]{1,64}$")
MOVE = re.compile(r"^[a-h][1-8][a-h][1-8][nbrq]?$")
TOKEN = re.compile(r"^[A-Za-z0-9+.-]{1,24}$")


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def parse_jobs(text: str) -> list[str]:
    ids = []
    for number, line in enumerate(text.split("\n"), 1):
        if not line.strip():
            continue
        parts = line.rstrip("\r").split("\t")
        require(len(parts) == 5, f"clock job line {number} needs 5 tab-separated fields")
        session, job_id, fen, moves, go = parts
        require(bool(ID.match(session)) and bool(ID.match(job_id)), f"bad session or id on line {number}")
        require(job_id not in ids, f"duplicate id {job_id}")
        require(fen == "startpos" or len(fen.split(" ")) == 6, f"bad FEN for {job_id}")
        require(all(MOVE.match(m) for m in moves.split(" ") if m), f"bad move list for {job_id}")
        tokens = go.split()
        require(bool(tokens) and tokens[0] == "go" and all(TOKEN.match(t) for t in tokens), f"bad go tokens for {job_id}")
        ids.append(job_id)
    require(bool(ids), "no clock jobs")
    return ids


def number(value) -> bool:
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def check_row(row: dict, job_id: str) -> None:
    require(isinstance(row, dict) and tuple(row) == FIELDS, f"{job_id}: unexpected fields")
    require(row["id"] == job_id, f"{job_id}: row order or id differs")
    require(row["plan"] in PLANS, f"{job_id}: unknown plan")
    timed = row["plan"] in ("clock", "movetime")
    for key in ("alloc", "hard"):
        require(number(row[key]) if timed else row[key] is None, f"{job_id}: {key} does not fit the plan")
    for key in ("soft", "gateMin"):
        require(number(row[key]) if row["plan"] == "clock" else row[key] is None, f"{job_id}: {key} does not fit the plan")
    require(row["gateMinStop"] is None or (row["plan"] == "clock" and number(row["gateMinStop"])), f"{job_id}: bad gate")
    require(row["mateInOne"] in (True, False) and (not row["mateInOne"] or row["plan"] == "depth1"), f"{job_id}: bad mate flag")
    if row["plan"] == "clock":
        require(row["alloc"] >= 1 and abs(row["hard"] - max(0, row["alloc"] - 5)) <= 1e-6, f"{job_id}: hard deadline is not alloc - 5")
        require(0 <= row["soft"] <= row["hard"], f"{job_id}: soft limit outside the hard limit")
    if row["plan"] == "depth1":
        require(row["depth"] == 1, f"{job_id}: depth-1 shortcut searched deeper")
    if row["plan"] == "none":
        require(row["legal"] == 0, f"{job_id}: no-move plan with legal moves")
    for key in ("fullmove", "material", "legal", "captures", "multiplier", "startClock"):
        require(number(row[key]), f"{job_id}: {key} is not a number")
    require(row["inCheck"] in (True, False), f"{job_id}: bad check flag")


def compare(rust: dict, reference: dict) -> None:
    diffs = []
    for key in FIELDS:
        a, b = rust[key], reference[key]
        if key in ("hard", "gateMinStop") and number(a) and number(b):
            tolerance = 1.0 if key == "hard" and reference["plan"] == "movetime" else 1e-6
            if abs(a - b) > tolerance:
                diffs.append(key)
        elif a != b or type(a) is bool and type(b) is not bool:
            diffs.append(key)
    if diffs:
        detail = {key: {"rust": rust[key], "coach2": reference[key]} for key in diffs}
        raise ValueError(f"{reference['id']}: differs in {', '.join(diffs)}: {json.dumps(detail)[:1500]}")


def coverage(rows: list[dict]) -> dict:
    plans = {plan: sum(1 for r in rows if r["plan"] == plan) for plan in PLANS}
    for plan, count in plans.items():
        require(count > 0, f"clock job set no longer covers plan {plan}")
    clock = [r for r in rows if r["plan"] == "clock"]
    checks = {
        "gateOn": sum(1 for r in clock if r["gateMinStop"] is not None),
        "gateOff": sum(1 for r in clock if r["gateMinStop"] is None),
        "mateInOne": sum(1 for r in rows if r["mateInOne"]),
        "singleMove": sum(1 for r in rows if r["plan"] == "depth1" and not r["mateInOne"]),
        "fractionalAlloc": sum(1 for r in clock if r["alloc"] != int(r["alloc"])),
        "inCheck": sum(1 for r in clock if r["inCheck"]),
        "minimumAlloc": sum(1 for r in clock if r["alloc"] == 1),
    }
    for key, count in checks.items():
        require(count > 0, f"clock job set no longer covers {key}")
    return {**plans, **checks}


def parse_rows(text: str) -> list[dict]:
    return [json.loads(line) for line in text.splitlines() if line.strip()]


def validate(executable: Path, jobs_path: Path, reference_path: Path) -> dict:
    jobs_text = jobs_path.read_text(encoding="utf-8")
    ids = parse_jobs(jobs_text)
    reference = parse_rows(reference_path.read_text(encoding="utf-8"))
    require(len(reference) == len(ids), "reference row count differs from the job count")
    for row, job_id in zip(reference, ids):
        check_row(row, job_id)
    covered = coverage(reference)
    before = hashlib.sha256(executable.read_bytes()).hexdigest()
    result = subprocess.run([str(executable), "--clock"], input=jobs_text.encode("utf-8"), capture_output=True,
                            check=False, timeout=600)
    require(result.returncode == 0, f"coach2-search-lab --clock failed: {result.stderr.decode('utf-8', 'replace')[-2000:]}")
    require(hashlib.sha256(executable.read_bytes()).hexdigest() == before, "executable changed during the run")
    rust = parse_rows(result.stdout.decode("utf-8"))
    require(len(rust) == len(ids), "Rust row count differs from the job count")
    for row, job_id, want in zip(rust, ids, reference):
        check_row(row, job_id)
        compare(row, want)
    return {"status": "PASS", "rows": len(ids), "coverage": covered, "executableSha256": before,
            "jobsSha256": hashlib.sha256(jobs_text.encode("utf-8")).hexdigest()}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--jobs", type=Path, required=True)
    parser.add_argument("--reference", type=Path, required=True)
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    try:
        report = validate(args.executable, args.jobs, args.reference)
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
