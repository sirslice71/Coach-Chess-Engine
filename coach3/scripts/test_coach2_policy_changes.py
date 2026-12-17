"""Sentinels: pinned Coach3 policy rows never weaken the released parity gates."""
import json
import tempfile
import unittest
from pathlib import Path

from coach2_policy_changes import DEFAULT_PATH, SUITES, PolicyChanges, canonical, digest

RELEASED = {"best": "e2e3", "score": 96, "nodes": 965}
COACH3 = {"best": "e2e3", "score": 97, "nodes": 900}


def write(rows) -> Path:
    handle = tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False, encoding="utf-8")
    handle.write("".join(json.dumps(row) + "\n" for row in rows))
    handle.close()
    return Path(handle.name)


def entry(row_id="kpk", released=RELEASED, coach3=COACH3, suite="search"):
    return {"suite": suite, "id": row_id, "releasedSha256": digest(released), "coach3": coach3}


class PolicyChangeTests(unittest.TestCase):
    def test_unpinned_rows_stay_released(self):
        policy = PolicyChanges("search", write([entry()]))
        self.assertIsNone(policy.expected("other", RELEASED))
        self.assertEqual(policy.expected("kpk", RELEASED), COACH3)
        self.assertEqual(policy.finish(), [])

    def test_changed_released_answer_fails(self):
        policy = PolicyChanges("search", write([entry()]))
        policy.expected("kpk", {**RELEASED, "score": 95})
        self.assertTrue(any("no longer matches" in p for p in policy.finish()))

    def test_pin_equal_to_released_fails(self):
        policy = PolicyChanges("search", write([entry(coach3=RELEASED)]))
        policy.expected("kpk", RELEASED)
        self.assertTrue(any("does not differ" in p for p in policy.finish()))

    def test_unreached_pin_fails(self):
        policy = PolicyChanges("search", write([entry(), entry("late")]))
        policy.expected("kpk", RELEASED)
        self.assertTrue(any("not reached: late" in p for p in policy.finish()))

    def test_other_suites_and_none_are_ignored(self):
        self.assertEqual(PolicyChanges("vclock", write([entry()])).finish(), [])
        self.assertIsNone(PolicyChanges("search", "none").expected("kpk", RELEASED))

    def test_malformed_and_duplicate_rows_are_refused(self):
        with self.assertRaises(ValueError):
            PolicyChanges("search", write([{**entry(), "extra": 1}]))
        with self.assertRaises(ValueError):
            PolicyChanges("search", write([entry(), entry()]))

    def test_committed_file_is_well_formed(self):
        rows = [json.loads(line) for line in DEFAULT_PATH.read_text(encoding="utf-8").splitlines() if line.strip()]
        self.assertTrue(rows)
        for suite in SUITES:
            policy = PolicyChanges(suite)
            self.assertEqual(len(policy.entries), sum(row["suite"] == suite for row in rows))
        for row in rows:
            self.assertEqual(len(row["releasedSha256"]), 64)
            self.assertNotEqual(canonical(row["coach3"]), "")


if __name__ == "__main__":
    unittest.main()
