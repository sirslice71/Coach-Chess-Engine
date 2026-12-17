"""Sentinels for the held-out openings and the Coach2-versus-Coach3 validator."""
import unittest
from pathlib import Path

from prepare_coach2_comparison import parse_openings, smoke_keys
from validate_coach2_comparison import games, protocol, summarize, clock_ms

ROOT = Path(__file__).resolve().parent.parent
START = "rnbqkbnr/pppp1ppp/8/4p3/8/5P2/PPPPP1PP/RNBQKBNR w KQkq - 0 2"
EPD = "rnbqkbnr/pppp1ppp/8/4p3/8/5P2/PPPPP1PP/RNBQKBNR w KQkq -"


def transcript(**change):
    hash3 = change.get("hash3", "256")
    variety = change.get("variety", "false")
    reply = change.get("reply", "d8h4")
    used = change.get("used", 100)
    go = change.get("go", "go wtime 8000 btime 8000 winc 80 binc 80")
    lines = [
        "1 >Coach2(0): setoption name Hash value 256",
        f"2 >Coach2(0): setoption name OpeningVariety value {variety}",
        f"3 >Coach3(1): setoption name Hash value {hash3}",
        "4 >Coach2(0): ucinewgame",
        f"5 >Coach2(0): position fen {START}",
        "6 >Coach2(0): go wtime 8000 btime 8000 winc 80 binc 80",
        "100 <Coach2(0): info depth 7 score cp 10 nodes 900 pv g2g4 d8h4",
        "105 <Coach2(0): bestmove g2g4",
        "106 >Coach3(1): ucinewgame",
        f"107 >Coach3(1): position fen {START} moves g2g4",
        f"108 >Coach3(1): {go}",
        f"{108 + used} <Coach3(1): info depth 9 score mate 1 nodes 4000 pv d8h4",
        f"{109 + used} <Coach3(1): bestmove {reply}",
    ]
    return lines + change.get("extra", [])


def pgn(first="Coach2", second="Coach3", result_b="1/2-1/2", fen=START):
    return (f'[White "{first}"]\n[Black "{second}"]\n[Result "0-1"]\n[FEN "{fen}"]\n[SetUp "1"]\n\n'
            f"2. g4 Qh4# 0-1\n\n"
            f'[White "{second}"]\n[Black "{first}"]\n[Result "{result_b}"]\n[FEN "{START}"]\n[SetUp "1"]\n\n'
            f"2. Nc3 Nc6 {result_b}\n\n")


class OpeningTests(unittest.TestCase):
    def test_committed_openings_are_valid_and_held_out(self):
        smoke = smoke_keys((ROOT / "src" / "fixtures.rs").read_text(encoding="utf-8"))
        self.assertEqual(len(smoke), 16)
        rows = parse_openings((ROOT / "reference-inputs" / "coach2-comparison-openings.tsv").read_text(encoding="utf-8"), smoke)
        self.assertEqual(len(rows), 24)

    def test_bad_openings_are_rejected(self):
        good = (ROOT / "reference-inputs" / "coach2-comparison-openings.tsv").read_text(encoding="utf-8")
        lines = good.splitlines()
        smoke = smoke_keys((ROOT / "src" / "fixtures.rs").read_text(encoding="utf-8"))
        smoke_line = "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6 d2d3 f8c5 e1g1 d7d6 c2c3 e8g8"
        bad_sets = [
            lines[:-1],
            lines[:-1] + [lines[0]],
            lines[:-1] + ["x-illegal\te2e4 e7e5 g1f3 b8c6 f1c4 g8f6 d2d3 f8c5 e1g1 d7d6 c2c3 e8e8"],
            lines[:-1] + ["x-short\te2e4 e7e5"],
            lines[:-1] + [f"x-smoke\t{smoke_line}"],
            lines[:-1] + ["x-dup\t" + lines[0].split("\t")[1]],
        ]
        for rows in bad_sets:
            with self.assertRaises(ValueError):
                parse_openings("\n".join(rows) + "\n", smoke)


class ProtocolTests(unittest.TestCase):
    def test_clean_transcript_passes(self):
        stats = protocol(transcript())
        self.assertEqual(stats["Coach3"]["searches"], 1)
        self.assertEqual(stats["Coach2"]["meanDepth"], 7)

    def test_failures_are_caught(self):
        for change in ({"hash3": "32"}, {"variety": "true"}, {"reply": "d8d7"}, {"reply": "0000"},
                       {"used": 8500}, {"go": "go movetime 1000"}, {"go": "go wtime 8000 btime 8000 winc 0 binc 0"},
                       {"go": "go wtime 8000 btime 8000 winc 80 binc 80 movestogo 10"},
                       {"extra": ["300 <Coach3(1): info string Illegal UCI move: e2e5"]},
                       {"extra": ["300 Warning: Coach3 stalled"]},
                       {"extra": ["301 >Coach3(1): setoption name OpeningVariety value false"]}):
            with self.assertRaises(ValueError, msg=change):
                lines = transcript(**change)
                if "extra" in change and "setoption" in change["extra"][0]:
                    lines += ["302 >Coach3(1): go wtime 8000 btime 8000 winc 80 binc 80"]
                protocol(lines)

    def test_unanswered_search_fails(self):
        with self.assertRaises(ValueError):
            protocol(transcript()[:-1])


class GameTests(unittest.TestCase):
    def test_paired_games_are_scored(self):
        result = games(pgn(), [EPD], 150)
        self.assertEqual(result["coach3"], {"wins": 1, "draws": 1, "losses": 0})
        self.assertEqual(result["pairPoints"], [1.5])
        summary = summarize({"pairPoints": [1.5, 1.0, 0.5, 2.0]})
        self.assertEqual(summary["coach3Score"], 0.625)
        self.assertEqual(summary["pairOutcomes"]["2.0"], 1)

    def test_bad_games_are_rejected(self):
        for text in (pgn(second="Coach2"), pgn(result_b="1-0"), pgn(result_b="*"),
                     pgn(fen="rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"), pgn().split("\n\n[White")[0]):
            with self.assertRaises(ValueError):
                games(text, [EPD], 150)
        with self.assertRaises(ValueError):
            games(pgn(), [EPD], 0)



class LongMatchTests(unittest.TestCase):
    def test_extended_starts_keep_original_prefix_and_never_reuse_a_pair(self):
        smoke = smoke_keys((ROOT / "src" / "fixtures.rs").read_text(encoding="utf-8"))
        original = (ROOT / "reference-inputs" / "coach2-comparison-openings.tsv").read_text()
        extra = (ROOT / "reference-inputs" / "coach2-long-match-additional.tsv").read_text()
        combined = original.rstrip("\n") + "\n" + extra
        default = parse_openings(original, smoke)
        all_rows = parse_openings(combined, smoke, 50)
        self.assertEqual(all_rows[:24], default)
        first = parse_openings(combined, smoke, 25, 0)
        second = parse_openings(combined, smoke, 25, 25)
        self.assertEqual(first + second, all_rows)
        self.assertEqual(len({r["epd"] for r in all_rows}), 50)
        for count, offset in [(51, 0), (25, 26), (0, 0), (1, -1)]:
            with self.assertRaises(ValueError):
                parse_openings(combined, smoke, count, offset)

    def test_chosen_increment_and_initial_clock_are_required(self):
        lines = [line.replace("8000", "60600").replace("winc 80 binc 80", "winc 600 binc 600")
                 for line in transcript()]
        self.assertEqual(protocol(lines, 600, 60000)["Coach3"]["searches"], 1)
        for increment, initial in [(80, 60000), (600, 8000)]:
            with self.assertRaises(ValueError):
                protocol(lines, increment, initial)
        with self.assertRaises(ValueError):
            protocol(transcript(), 600, 60000)


    def test_cutechess_initial_increment_is_exact_not_a_tolerance(self):
        # Pinned upstream TimeControl::initialize semantics;not a widened clock margin.
        default_lines = [line.replace("8000", "8080") for line in transcript()]
        self.assertEqual(protocol(default_lines, 80, 8000)["Coach2"]["searches"], 1)
        with self.assertRaises(ValueError):
            protocol(transcript(), 80, 8000)
        zero = [line.replace("8000", "60000").replace("winc 80 binc 80", "winc 0 binc 0")
                for line in transcript()]
        self.assertEqual(protocol(zero, 0, 60000)["Coach3"]["searches"], 1)

    def test_clock_precision_and_defaults(self):
        self.assertEqual(clock_ms("8", True), 8000)
        self.assertEqual(clock_ms("0.08"), 80)
        self.assertEqual(clock_ms("60", True), 60000)
        self.assertEqual(clock_ms("0.6"), 600)
        self.assertEqual(clock_ms("0"), 0)
        for text in ["-1", "0.0001", "NaN", "Infinity"]:
            with self.assertRaises(ValueError):
                clock_ms(text)
        with self.assertRaises(ValueError):
            clock_ms("0", True)

if __name__ == "__main__":
    unittest.main()
