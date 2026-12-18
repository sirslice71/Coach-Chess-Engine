"""Offline parser sentinels; no engines, games or suite downloads."""
import importlib.util
from pathlib import Path
import tempfile
import unittest
import chess

spec = importlib.util.spec_from_file_location("tactics", Path(__file__).parent / "coach3_tactics" / "bench.py")
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)

class Parsing(unittest.TestCase):
    def parse(self, text, suite):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "sample.epd"
            path.write_text(text, encoding="utf-8")
            return bench.read_cases(path, suite)
    def test_partial_credit_and_theme(self):
        board = chess.Board()
        line = board.epd() + ' bm e4; id "STS(v1.0) Undermine.001"; c0 "e4=10, d4=4";'
        case = self.parse(line, "STS")[0]
        self.assertEqual(case["points"], {"e2e4": 10, "d2d4": 4})
        self.assertEqual(case["theme"], "STS(v1.0) Undermine")
    def test_promotion_equals_is_not_points_separator(self):
        board = chess.Board("7k/2P5/8/8/8/8/8/K7 w - - 0 1")
        san = board.san(chess.Move.from_uci("c7c8q"))
        case = self.parse(board.epd() + ' bm ' + san + '; id "STS(v9.0) Promotion.001"; c0 "' + san + '=10";', "STS")[0]
        self.assertEqual(case["points"], {"c7c8q": 10})
    def test_avoid_overrides_best(self):
        board = chess.Board()
        case = self.parse(board.epd() + ' bm e4 d4; am e4; id "WAC.001";', "WAC")[0]
        self.assertEqual(case["points"], {"d2d4": 1})
    def test_duplicate_ids_rejected(self):
        line = chess.Board().epd() + ' bm e4; id "WAC.001";'
        with self.assertRaises(AssertionError):
            self.parse(line + "\n" + line, "WAC")

if __name__ == "__main__":
    unittest.main()
