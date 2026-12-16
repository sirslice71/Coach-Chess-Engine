"""Sentinels for the Coach2 search parity gate: it must reject every kind of drift."""
import copy
import unittest
from verify_coach2_search import FIELDS, STATS, check_row, compare, coverage, parse_jobs


def row(job_id="a", depth=3):
    return {"id": job_id, "best": "e2e4", "score": 30, "depth": depth, "nodes": 100, "leafNodes": 90,
            "cutoffs": 20, "pv": ["e2e4", "e7e5"], "root": [["e2e4", 30, "exact"], ["d2d4", 10, "upper"]],
            "stop": "depth", "stats": {key: 1 for key in STATS}}


class SearchGateTests(unittest.TestCase):
    def test_parse_jobs_accepts_the_documented_format(self):
        jobs = parse_jobs("a\tstartpos\te2e4 e7e5\t3\nb\t8/8/8/8/8/8/8/K1k5 w - - 0 1\t\t8\n")
        self.assertEqual(jobs, [{"id": "a", "depth": 3}, {"id": "b", "depth": 8}])

    def test_parse_jobs_rejects_bad_input(self):
        for text in ("a\tstartpos\t\t0\n", "a\tstartpos\t\t11\n", "a\tstartpos\te2e9\t3\n",
                     "a\tstartpos\t\t3\na\tstartpos\t\t3\n", "a b\tstartpos\t\t3\n", "a\tstartpos\t3\n", ""):
            with self.assertRaises(ValueError):
                parse_jobs(text)

    def test_every_field_and_counter_is_compared(self):
        base = row()
        check_row(base, {"id": "a", "depth": 3})
        compare(copy.deepcopy(base), base)
        changes = {"best": "d2d4", "score": 31, "depth": 4, "nodes": 101, "leafNodes": 91, "cutoffs": 21,
                   "pv": ["e2e4"], "root": [["e2e4", 30, "lower"], ["d2d4", 10, "upper"]], "stop": "time"}
        self.assertEqual(set(changes) | {"id", "stats"}, set(FIELDS))
        for key, value in changes.items():
            changed = copy.deepcopy(base)
            changed[key] = value
            with self.assertRaises(ValueError):
                compare(changed, base)
        for key in STATS:
            changed = copy.deepcopy(base)
            changed["stats"][key] += 1
            with self.assertRaises(ValueError):
                compare(changed, base)

    def test_inconsistent_rows_are_rejected(self):
        job = {"id": "a", "depth": 3}
        bad = []
        for mutate in (lambda r: r.update(depth=2), lambda r: r.update(pv=["d2d4"]),
                       lambda r: r.update(best="g1f3", pv=["g1f3"]), lambda r: r["root"].append(["e2e4", 1, "exact"]),
                       lambda r: r.update(score=True), lambda r: r["stats"].pop("se"),
                       lambda r: r["stats"].update(lmr=-1), lambda r: r.update(id="b")):
            changed = row()
            mutate(changed)
            bad.append(changed)
        for changed in bad:
            with self.assertRaises(ValueError):
                check_row(changed, job)

    def test_coverage_requires_every_heuristic(self):
        self.assertEqual(coverage([row()]), {key: 1 for key in STATS})
        for key in STATS:
            missing = row()
            missing["stats"][key] = 0
            with self.assertRaises(ValueError):
                coverage([missing])


if __name__ == "__main__":
    unittest.main()
