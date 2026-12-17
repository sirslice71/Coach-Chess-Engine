"""Write reference-inputs/coach2-draw-policy-changes.jsonl from a reviewed candidate.

Run only when a deliberate, user-approved policy change lands. It runs the
candidate against the released 2.0.0 references with no pins and records every
row that differs, by suite and id, with the hash of the released answer and the
full Coach3 answer. Review the printed list before committing the file: every
row must be explained by the approved change.

Usage:
  python scripts/pin_coach2_policy_changes.py --lab LAB --uci UCI \
      --search-reference REF.jsonl --vclock-reference VREF.jsonl --uci-reference UREF.jsonl
"""
from __future__ import annotations

import argparse
import json
import subprocess
from pathlib import Path

import verify_coach2_search as search
import verify_coach2_uci as uci
import verify_coach2_vclock as vclock
from coach2_policy_changes import DEFAULT_PATH, digest

ROOT = Path(__file__).resolve().parent.parent


def lab_rows(lab: str, jobs: Path, flags: tuple[str, ...] = ()) -> list[dict]:
    done = subprocess.run([lab, *flags], input=jobs.read_bytes(), capture_output=True, check=True, timeout=1800)
    return [json.loads(line) for line in done.stdout.decode("utf-8").splitlines() if line.strip()]


def suite_rows(suite: str, lab: str, jobs: Path, reference: Path, fields, flags=()) -> list[dict]:
    refs = [json.loads(line) for line in reference.read_text(encoding="utf-8").splitlines() if line.strip()]
    got = lab_rows(lab, jobs, flags)
    assert len(refs) == len(got)
    pinned = []
    for ref, answer in zip(refs, got):
        assert ref["id"] == answer["id"]
        released = {key: ref[key] for key in fields}
        coach3 = {key: answer[key] for key in fields}
        if released != coach3:
            pinned.append({"suite": suite, "id": ref["id"], "releasedSha256": digest(released), "coach3": coach3})
    return pinned


def uci_rows(executable: str, reference: Path) -> list[dict]:
    rows = uci.parse_script((ROOT / "reference-inputs/coach2-uci-script.tsv").read_text(encoding="utf-8"))
    refs = uci.read_reference(reference.read_text(encoding="utf-8"), rows)
    seen = {}
    original = uci.compare

    def record(row, ref, got):
        problem = original(row, ref, got)
        if problem:
            seen[row["id"]] = (ref["lines"], list(got))
        return problem

    uci.compare = record
    try:
        report = uci.verify(executable, rows, refs, None)
    finally:
        uci.compare = original
    pinned = []
    for item in report["mismatches"]:
        released, got = seen[item["id"]]
        pinned.append({"suite": "uci", "id": item["id"], "releasedSha256": digest(released), "coach3": got})
    return pinned


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--lab", required=True)
    parser.add_argument("--uci", required=True)
    parser.add_argument("--search-reference", type=Path, required=True)
    parser.add_argument("--vclock-reference", type=Path, required=True)
    parser.add_argument("--uci-reference", type=Path, required=True)
    parser.add_argument("--output", type=Path, default=DEFAULT_PATH)
    args = parser.parse_args()
    rows = suite_rows("search", args.lab, ROOT / "reference-inputs/coach2-search-jobs.tsv",
                      args.search_reference, search.FIELDS)
    rows += suite_rows("vclock", args.lab, ROOT / "reference-inputs/coach2-vclock-jobs.tsv",
                       args.vclock_reference, vclock.FIELDS, ("--vclock",))
    rows += uci_rows(args.uci, args.uci_reference)
    args.output.write_text("".join(json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n" for row in rows),
                           encoding="utf-8")
    for row in rows:
        print(row["suite"], row["id"])
    print(f"{len(rows)} pinned rows written to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
