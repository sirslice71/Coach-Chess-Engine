"""Sentinels for the Coach2 UCI front-end parity gate."""
import unittest
from verify_coach2_uci import NO_POSITION, RefusedPositionPolicy, compare, coverage, parse_script, read_reference


def row(mode="exact", row_id="u1"):
    return {"session": "s", "id": row_id, "mode": mode, "command": "go depth 2"}


def ref(lines, mode="exact", legal=None, row_id="u1"):
    out = {"id": row_id, "session": "s", "mode": mode, "command": "go depth 2", "lines": lines}
    if legal is not None:
        out["legal"] = legal
    return out


SEARCHED = ["info depth 2 score cp 12 nodes 40 pv e2e4 e7e5", "bestmove e2e4"]


class UciGateTests(unittest.TestCase):
    def test_script_is_validated(self):
        self.assertEqual(len(parse_script("s\tu1\texact\tgo depth 2\n")), 1)
        for text in ("s\tu1\texact\n", "s\tu1\tfuzzy\tgo depth 2\n", "s\tu1\texact\tquit\n", "s\tu1\texact\tisready\n",
                     "s\tu1\texact\tgo depth 2\ns\tu1\texact\tgo depth 3\n", "s\tu 1\texact\tgo\n",
                     "s\tu1\texact\tgo $(x)\n", ""):
            with self.assertRaises(ValueError):
                parse_script(text)

    def test_reference_must_line_up(self):
        rows = parse_script("s\tu1\texact\tgo depth 2\n")
        read_reference('{"id":"u1","session":"s","mode":"exact","command":"go depth 2","lines":[]}\n', rows)
        for text in ("", '{"id":"u2","session":"s","mode":"exact","command":"go depth 2","lines":[]}\n',
                     '{"id":"u1","session":"s","mode":"exact","command":"go depth 3","lines":[]}\n',
                     '{"id":"u1","session":"s","mode":"exact","command":"go depth 2","lines":"x"}\n'):
            with self.assertRaises(ValueError):
                read_reference(text, rows)
        shape = parse_script("s\tu1\tshape\tgo depth 2\n")
        with self.assertRaises(ValueError):
            read_reference('{"id":"u1","session":"s","mode":"shape","command":"go depth 2","lines":[]}\n', shape)

    def test_exact_rows_need_every_line(self):
        self.assertIsNone(compare(row(), ref(SEARCHED), list(SEARCHED)))
        for got in (SEARCHED[:1], SEARCHED + ["info string x"], [SEARCHED[0].replace("cp 12", "cp 13"), SEARCHED[1]],
                    [SEARCHED[0], "bestmove d2d4"], [SEARCHED[0].replace("40", "41"), SEARCHED[1]]):
            self.assertIsNotNone(compare(row(), ref(SEARCHED), got))

    def test_timed_rows_check_shape_and_legality(self):
        base = ref(["info depth 5 score cp 3 nodes 900 pv d2d4", "bestmove d2d4"], "shape", ["e2e4", "d2d4"])
        self.assertIsNone(compare(row("shape"), base, ["info depth 7 score cp -8 nodes 5000 pv e2e4 e7e5", "bestmove e2e4"]))
        for got in (["bestmove e2e4"], ["info depth 7 score cp 1 nodes 1 pv a2a3", "bestmove a2a3"],
                    ["info depth 7 score cp 1 nodes 1", "bestmove 0000"], ["info string x", "bestmove e2e4"],
                    ["info depth 7 score cp 1 nodes 1 pv e2e4", "bestmove e2e4", "info string x"]):
            self.assertIsNotNone(compare(row("shape"), base, got), got)
        none = ref(["info depth 0 score mate 0 nodes 0", "bestmove 0000"], "shape", [])
        self.assertIsNone(compare(row("shape"), none, ["info depth 0 score mate 0 nodes 0", "bestmove 0000"]))
        self.assertIsNotNone(compare(row("shape"), none, ["info depth 1 score cp 0 nodes 1 pv e2e4", "bestmove e2e4"]))

    def test_options_require_every_line_in_order(self):
        lines = ["id name Coach 2.0.0", "option name Hash type spin default 256 min 1 max 512",
                 "option name OpeningVariety type check default true", "uciok"]
        good = ["id name Coach3", "option name Hash type spin default 256 min 1 max 512",
                "option name OpeningVariety type check default true", "uciok"]
        self.assertIsNone(compare(row("options"), ref(lines, "options"), good))
        self.assertIsNotNone(compare(row("options"), ref(lines, "options"), good[:1] + good[2:]))
        self.assertIsNotNone(compare(row("options"), ref(lines, "options"), good[:2]))
        self.assertIsNotNone(compare(row("options"), ref(lines, "options"), [good[0],good[2],good[1],good[3]]))
        changed = ["option name Hash type spin default 32 min 1 max 512", "uciok"]
        self.assertIsNotNone(compare(row("options"), ref(lines, "options"), changed))

    def test_coverage_requires_each_case(self):
        refs = [ref([f"info depth 2 score cp {i} nodes 5 pv e2e4", "bestmove e2e4"], row_id=f"r{i}") for i in range(100)]
        extras = [ref(["info depth 1 score mate 1 nodes 3 pv d8h4", "bestmove d8h4"], row_id="m"),
                  ref(["info depth 0 score mate 0 nodes 0"], row_id="n"), ref(["bestmove 0000"], row_id="z"),
                  ref(["info string Hash rejected: 0"], row_id="h"), ref(["info string Illegal UCI move: e2e5"], row_id="i"),
                  ref(["info string This go variant is not supported in the current UCI mode"], row_id="g")]
        coverage(refs + extras)
        for drop in range(len(extras)):
            with self.assertRaises(ValueError):
                coverage(refs + extras[:drop] + extras[drop + 1:])
        with self.assertRaises(ValueError):
            coverage(refs[2:] + extras)

    def test_refused_position_policy_is_explicit_and_bounded(self):
        policy = RefusedPositionPolicy()
        refused = ["info string Unsupported position command: foo", "bestmove 0000"]
        self.assertIsNone(policy.expect("go depth 2", SEARCHED))
        self.assertEqual(policy.expect("position foo", refused), ([], "refused position is silent"))
        self.assertEqual(policy.expect("go depth 2", SEARCHED)[0], NO_POSITION)
        self.assertIsNone(policy.expect("setoption name Hash value 1", []))
        self.assertEqual(policy.expect("go movetime 5", SEARCHED)[0], NO_POSITION)
        self.assertIsNone(policy.expect("position startpos", []))
        self.assertIsNone(policy.expect("go depth 2", SEARCHED))
        policy.expect("position foo", refused)
        self.assertIsNone(policy.expect("ucinewgame", []))
        self.assertIsNone(policy.expect("go depth 2", SEARCHED))
        # Only the released two-line refusal shape triggers the policy.
        self.assertIsNone(policy.expect("position startpos", ["info string x"]))
        self.assertIsNone(policy.expect("go depth 2", SEARCHED))
        # The policy expectation is compared exactly: the released lines fail.
        lines, _ = RefusedPositionPolicy().expect("position foo", refused)
        self.assertIsNotNone(compare(row(), ref(lines), refused))
        self.assertIsNone(compare(row(), ref(lines), []))


if __name__ == "__main__":
    unittest.main()
