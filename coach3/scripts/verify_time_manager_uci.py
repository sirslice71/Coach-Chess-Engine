"""Require the new option exactly, then run the unchanged frozen UCI verifier.

No search response or old option declaration is exempted. Only the separately
asserted additive TimeManagerV2 declaration is removed for the frozen handshake.
"""
import sys
import unittest
import verify_coach2_uci as frozen

OPTION = "option name TimeManagerV2 type check default false"
_original_compare = frozen.compare


def compare(row, reference, got):
    if row["mode"] == "options":
        if got.count(OPTION) != 1 or got[-2:] != [OPTION, "uciok"]:
            return "TimeManagerV2 must be advertised once, default false, immediately before uciok"
        got = got[:-2] + got[-1:]
    return _original_compare(row, reference, got)


class OptionContractTests(unittest.TestCase):
    def test_only_exact_addition_is_accepted(self):
        old = ["option name Hash type spin default 256 min 1 max 512", "uciok"]
        ref = {"lines": old}
        row = {"mode": "options"}
        valid = old[:-1] + [OPTION, "uciok"]
        self.assertIsNone(compare(row, ref, valid))
        for bad in [old, valid + [OPTION], [OPTION] + old,
                    old[:-1] + [OPTION.replace("false", "true"), "uciok"],
                    old[:-1] + ["option name Other type check default false", OPTION, "uciok"]]:
            self.assertIsNotNone(compare(row, ref, bad), bad)

    def test_exact_responses_remain_exact(self):
        row = {"mode": "exact"}
        ref = {"lines": ["bestmove e2e4"]}
        self.assertIsNone(compare(row, ref, ["bestmove e2e4"]))
        self.assertIsNotNone(compare(row, ref, ["bestmove d2d4"]))


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        unittest.main(argv=[sys.argv[0]])
    else:
        frozen.compare = compare
        sys.exit(frozen.main())
