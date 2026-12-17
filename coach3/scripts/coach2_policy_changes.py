"""Pinned rows where Coach3 deliberately answers differently from released 2.0.0.

The draw-policy fixes (user decision, 2026-12-17) make two outcomes correct
that released 2.0.0 gets wrong:
- a mating move on the move that reaches the 50-move limit (or a repetition)
  is a mate, not a draw;
- a position with no mating material (K v K, K+minor v K, K+B v K+B on bishops
  of one colour) is a dead draw and scores 0 at once.

Each changed row is listed by suite and id in
reference-inputs/coach2-draw-policy-changes.jsonl with:
- releasedSha256: the canonical hash of the released 2.0.0 answer, so the
  pin applies only while the frozen reference still says exactly that;
- coach3: the full answer Coach3 must give instead, compared exactly.

Nothing is waived. A pinned row whose released answer changed, whose Coach3
answer equals the released one, or that the run never reached fails the gate,
and every row not listed must still match released 2.0.0 exactly.
"""
from __future__ import annotations

import hashlib
import json
from pathlib import Path

DEFAULT_PATH = Path(__file__).resolve().parent.parent / "reference-inputs" / "coach2-draw-policy-changes.jsonl"
SUITES = ("search", "vclock", "uci")
REASON = "draw policy: mate before the draw rule, dead material is a draw"


def canonical(value) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def digest(value) -> str:
    return hashlib.sha256(canonical(value).encode("utf-8")).hexdigest()


class PolicyChanges:
    """Expected Coach3 answers for the pinned rows of one suite."""

    def __init__(self, suite: str, path: str | Path | None = DEFAULT_PATH) -> None:
        if suite not in SUITES:
            raise ValueError(f"unknown policy suite {suite}")
        self.suite = suite
        self.entries: dict[str, dict] = {}
        self.rows: list[dict] = []
        self.problems: list[str] = []
        if path is None or str(path) == "none":
            return
        for number, line in enumerate(Path(path).read_text(encoding="utf-8").splitlines(), 1):
            if not line.strip():
                continue
            entry = json.loads(line)
            if set(entry) != {"suite", "id", "releasedSha256", "coach3"} or entry["suite"] not in SUITES:
                raise ValueError(f"{path}:{number}: malformed policy row")
            if entry["suite"] != suite:
                continue
            if entry["id"] in self.entries:
                raise ValueError(f"{path}:{number}: duplicate policy row {entry['id']}")
            self.entries[entry["id"]] = entry

    def expected(self, row_id: str, released):
        """Coach3's pinned answer for row_id, or None when the row is not pinned."""
        entry = self.entries.get(row_id)
        if entry is None:
            return None
        if digest(released) != entry["releasedSha256"]:
            self.problems.append(f"{row_id}: released answer no longer matches its pinned draw-policy row")
        elif canonical(entry["coach3"]) == canonical(released):
            self.problems.append(f"{row_id}: pinned draw-policy row does not differ from released")
        self.rows.append({"id": row_id, "reason": REASON, "released": released, "coach3": entry["coach3"]})
        return entry["coach3"]

    def finish(self) -> list[str]:
        """Every problem found, including pinned rows the run never reached."""
        reached = {row["id"] for row in self.rows}
        missing = sorted(set(self.entries) - reached)
        if missing:
            self.problems.append(f"pinned draw-policy rows not reached: {', '.join(missing)}")
        return self.problems
