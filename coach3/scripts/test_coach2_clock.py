"""Sentinels for the Coach2 clock-policy parity gate."""
import copy
import unittest
from verify_coach2_clock import FIELDS, PLANS, check_row, compare, coverage, parse_jobs


def clock_row(job_id="c1"):
    return {"id": job_id, "plan": "clock", "depth": 64, "alloc": 6885, "hard": 6880, "soft": 3784.0000000000005,
            "gateMin": 48492, "gateMinStop": 2752, "mateInOne": False, "fullmove": 13, "material": 5830,
            "inCheck": False, "legal": 21, "captures": 2, "multiplier": 1.35, "startClock": 121230}


def plain(job_id, plan, **extra):
    row = {key: None for key in FIELDS}
    row.update(id=job_id, plan=plan, mateInOne=False, fullmove=1, material=7840, inCheck=False, legal=20,
               captures=0, multiplier=0.3, startClock=0)
    row.update(extra)
    return row


class ClockGateTests(unittest.TestCase):
    def test_jobs_are_validated(self):
        self.assertEqual(parse_jobs("s\tc1\tstartpos\te2e4\tgo wtime 1 btime 1\n"), ["c1"])
        for text in ("s\tc1\tstartpos\t\twtime 1\n", "s\tc1\tstartpos\te2e9\tgo\n", "s\tc1\tstartpos\t\tgo\ns\tc1\tstartpos\t\tgo\n",
                     "s\tc 1\tstartpos\t\tgo\n", "s\tc1\tstartpos\tgo\n", "s\tc1\tstartpos\t\tgo $(x)\n", ""):
            with self.assertRaises(ValueError):
                parse_jobs(text)

    def test_every_field_is_compared(self):
        base = clock_row()
        check_row(base, "c1")
        compare(copy.deepcopy(base), base)
        for key in FIELDS:
            if key == "id":
                continue
            changed = copy.deepcopy(base)
            value = changed[key]
            changed[key] = (not value) if isinstance(value, bool) else "depth" if key == "plan" else value + 1
            with self.assertRaises(ValueError, msg=key):
                compare(changed, base)

    def test_clock_offsets_have_tight_tolerance(self):
        base = clock_row()
        near = copy.deepcopy(base)
        near["hard"] += 1e-9
        compare(near, base)
        far = copy.deepcopy(base)
        far["gateMinStop"] += 1e-3
        with self.assertRaises(ValueError):
            compare(far, base)
        movetime = plain("m", "movetime", depth=64, alloc=1000, hard=945)
        close = dict(movetime, hard=945.4)
        compare(close, movetime)
        with self.assertRaises(ValueError):
            compare(dict(movetime, hard=946.5), movetime)

    def test_inconsistent_rows_are_rejected(self):
        for mutate in (lambda r: r.update(hard=r["alloc"]), lambda r: r.update(soft=r["hard"] + 1),
                       lambda r: r.update(mateInOne=True), lambda r: r.update(plan="ponder"),
                       lambda r: r.update(gateMin=None), lambda r: r.update(legal="21"), lambda r: r.pop("soft")):
            row = clock_row()
            mutate(row)
            with self.assertRaises(ValueError):
                check_row(row, "c1")
        with self.assertRaises(ValueError):
            check_row(plain("n", "none", legal=3), "n")
        with self.assertRaises(ValueError):
            check_row(plain("d", "depth1", depth=2), "d")

    def test_coverage_requires_each_case(self):
        # Each row is the only one covering at least one required case.
        rows = [clock_row("a"), dict(clock_row("b"), gateMinStop=None, alloc=4.8, hard=0, soft=0),
                dict(clock_row("c"), gateMinStop=None, alloc=1, hard=0, soft=0),
                dict(clock_row("c2"), gateMinStop=None, inCheck=True),
                plain("d", "depth", depth=3), plain("e", "depth1", depth=1, mateInOne=True), plain("f", "depth1", depth=1),
                plain("g", "movetime", depth=64, alloc=30, hard=0), plain("h", "none", legal=0), plain("i", "unsupported")]
        result = coverage(rows)
        self.assertEqual(set(PLANS) <= set(result), True)
        for drop in range(len(rows)):
            with self.assertRaises(ValueError):
                coverage(rows[:drop] + rows[drop + 1:])


if __name__ == "__main__":
    unittest.main()
