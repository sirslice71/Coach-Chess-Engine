import unittest
import mate_sweep as sweep


class DiagnosticTests(unittest.TestCase):
    fen = "k7/2Q5/2K5/8/8/8/8/8 w - - 0 1"

    def row(self, score=99999, pv=None):
        return {"id": "test", "best": "c7b7", "score": score, "depth": 1,
                "pv": ["c7b7"] if pv is None else pv, "root": [], "stop": "depth"}

    def test_score_and_complete_pv_are_independent(self):
        fixture = {"fen": self.fen, "expectedMate": 1}
        mate = sweep.observation(self.row(), fixture, 1)
        self.assertTrue(mate["referenceSignMate"])
        self.assertTrue(mate["completeReferenceMatingPv"])
        truncated = sweep.observation(self.row(pv=[]), fixture, 1)
        self.assertTrue(truncated["referenceSignMate"])
        self.assertFalse(truncated["completeReferenceMatingPv"])
        finite = sweep.observation(self.row(score=100), fixture, 1)
        self.assertFalse(finite["mateClass"])
        self.assertTrue(finite["completeReferenceMatingPv"])

    def test_wrong_sign_and_illegal_pv_are_not_successes(self):
        wrong = sweep.observation(self.row(), {"fen": self.fen, "expectedMate": -1}, 1)
        self.assertTrue(wrong["wrongSignMate"])
        self.assertFalse(wrong["referenceSignMate"])
        self.assertFalse(wrong["completeReferenceMatingPv"])
        with self.assertRaises(ValueError):
            sweep.replay(self.fen, ["a1a8"])

    def test_comparison_handles_missing_results_explicitly(self):
        self.assertEqual(sweep.compare(5, 6), "later")
        self.assertEqual(sweep.compare(6, 5), "earlier")
        self.assertEqual(sweep.compare(5, 5), "equal")
        self.assertEqual(sweep.compare(None, None), "neither")
        self.assertEqual(sweep.compare(5, None), "pawn_missing")
        self.assertEqual(sweep.compare(None, 5), "off_missing")

    def test_thresholds_do_not_count_arbitrary_huge_values(self):
        fixture = {"fen": self.fen, "expectedMate": 1}
        self.assertTrue(sweep.observation(self.row(score=90000), fixture, 1)["mateClass"])
        self.assertFalse(sweep.observation(self.row(score=89999), fixture, 1)["mateClass"])
        self.assertFalse(sweep.observation(self.row(score=100001), fixture, 1)["mateClass"])


if __name__ == "__main__":
    unittest.main()
