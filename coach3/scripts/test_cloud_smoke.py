"""Synthetic validator tests; never start an engine."""
import copy
import json
import tempfile
import unittest
from pathlib import Path

import chess
import chess.pgn

import validate_cloud_smoke as validator


class SmokeValidationTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="coach-cloud-validator-")
        self.addCleanup(self.temp.cleanup)
        self.directory = Path(self.temp.name)
        self.games = []
        for index, moves in enumerate((
            ["f2f3", "e7e5", "g2g4", "d8h4"],
            ["e2e4", "e7e5", "g1f3", "b8c6"],
        )):
            game = chess.pgn.Game()
            game.headers["White"] = validator.REFERENCE if index == 0 else validator.CANDIDATE
            game.headers["Black"] = validator.CANDIDATE if index == 0 else validator.REFERENCE
            game.headers["Result"] = "0-1" if index == 0 else "1/2-1/2"
            board = game.board()
            node = game
            for text in moves:
                move = board.parse_uci(text)
                node = node.add_variation(move)
                board.push(move)
            self.games.append(game)
        (self.directory / "openings.epd").write_text(
            chess.STARTING_BOARD_FEN + ' w KQkq - id "unit";\n', encoding="utf-8"
        )
        self.config = {
            "mode": "run", "pairs": 1, "games": 2, "seed": 20261215,
            "maxMovesAdjudication": 2, "hashMb": 32, "threads": 1,
            "concurrency": 1, "timeMarginMs": 20, "openingPolicyId": "smoke16",
            "cloud": True, "ponder": False, "pairedColors": True,
            "timingEligible": False, "debugProtocol": True, "fixedSecondsPerMove": 0.2,
            "referenceSha256": "A" * 64, "candidateSha256": "B" * 64,
            "labSha256": "C" * 64, "cuteChessSha256": "D" * 64,
            "openingsSha256": validator.digest(self.directory / "openings.epd"),
            "arguments": [
                "-debug", "all", "-each", "st=0.2", "timemargin=20",
                "option.Hash=32", "option.Threads=1", "-games", "2", "-rounds", "1",
                "-repeat", "2", "-concurrency", "1", "-srand", "20261215",
                "-maxmoves", "2",
            ],
        }
        self.write_config()
        self.write_pgn()
        self.records = []
        tick = 0

        def add(direction, player, body, delay=1):
            nonlocal tick
            tick += delay
            engine_id = 0 if player == validator.REFERENCE else 1
            self.records.append({
                "elapsedMs": float(tick), "receivedUtc": "2026-12-15T00:00:00Z",
                "line": f"{tick} {direction}{player}({engine_id}): {body}",
            })

        for player in (validator.REFERENCE, validator.CANDIDATE):
            add("<", player, "option name Hash type spin default 32 min 1 max 256")
            add("<", player, "option name Threads type spin default 1 min 1 max 1")
        for game in self.games:
            board = game.board()
            for move in game.mainline_moves():
                player = game.headers["White" if board.turn else "Black"]
                add(">", player, f"position fen {board.fen()}")
                add(">", player, "go movetime 200")
                add("<", player, f"info depth 3 nodes 123 time 100 score cp 0 pv {move.uci()}", delay=90)
                add("<", player, f"bestmove {move.uci()}", delay=10)
                board.push(move)
        self.write_records()
        (self.directory / "completion.json").write_text('{"exitCode":0}', encoding="utf-8")

    def write_config(self):
        (self.directory / "config.json").write_text(json.dumps(self.config), encoding="utf-8")

    def write_pgn(self):
        (self.directory / "match.pgn").write_text(
            "\n\n".join(str(game) for game in self.games) + "\n\n", encoding="utf-8"
        )

    def write_records(self):
        (self.directory / "protocol.jsonl").write_text(
            "\n".join(json.dumps(row) for row in self.records) + "\n", encoding="utf-8"
        )

    def validate(self):
        return validator.validate_run(self.directory, pairs=1, max_moves=2)

    def test_valid_pair_candidate_score_and_protocol_agree(self):
        result = self.validate()
        self.assertEqual(result["status"], "PASS")
        self.assertEqual(result["candidateWins"], 1)
        self.assertEqual(result["candidateLosses"], 0)
        self.assertEqual(result["draws"], 1)
        self.assertEqual(result["candidateScorePercent"], 75)
        self.assertEqual(result["legalProtocolMoves"], 8)

    def test_rejects_changed_settings_and_duplicate_arguments(self):
        original = copy.deepcopy(self.config)
        for key, value in (("timeMarginMs", 100), ("threads", 2), ("timingEligible", True),
                           ("openingPolicyId", "legacy"), ("seed", 7), ("cloud", False)):
            with self.subTest(key=key):
                self.config = copy.deepcopy(original)
                self.config[key] = value
                self.write_config()
                with self.assertRaises(ValueError):
                    self.validate()
        self.config = copy.deepcopy(original)
        self.config["arguments"] += ["-repeat", "2"]
        self.write_config()
        with self.assertRaises(ValueError):
            self.validate()

    def test_rejects_wrong_colors_or_nonterminal_win(self):
        self.games[1].headers["White"] = validator.REFERENCE
        self.games[1].headers["Black"] = validator.CANDIDATE
        self.write_pgn()
        with self.assertRaises(ValueError):
            self.validate()
        self.games[1].headers["White"] = validator.CANDIDATE
        self.games[1].headers["Black"] = validator.REFERENCE
        self.games[1].headers["Result"] = "1-0"
        self.write_pgn()
        with self.assertRaises(ValueError):
            self.validate()

    def test_rejects_incomplete_games_or_protocol(self):
        self.games[1].headers["Result"] = "*"
        self.write_pgn()
        with self.assertRaises(ValueError):
            self.validate()
        self.games[1].headers["Result"] = "1/2-1/2"
        self.write_pgn()
        self.records.pop()
        self.write_records()
        with self.assertRaises(ValueError):
            self.validate()

    def test_rejects_illegal_null_positions_and_pv(self):
        for command in ("position startpos moves e2e5", "position startpos moves 0000"):
            with self.subTest(command=command), self.assertRaises(ValueError):
                validator.position_command(command)
        index = next(i for i, row in enumerate(self.records) if "info depth" in row["line"])
        self.records[index]["line"] = self.records[index]["line"].split(" pv ")[0] + " pv 0000"
        self.write_records()
        with self.assertRaises(ValueError):
            self.validate()

    def test_rejects_illegal_bestmove(self):
        first = next(i for i, row in enumerate(self.records) if ": bestmove " in row["line"])
        self.records[first]["line"] = self.records[first]["line"].split(": bestmove ")[0] + ": bestmove e2e5"
        self.write_records()
        with self.assertRaises(ValueError):
            self.validate()

    def test_rejects_clock_overrun_without_margin_relaxation(self):
        index = next(i for i, row in enumerate(self.records) if "info depth" in row["line"])
        self.records[index]["line"] = self.records[index]["line"].replace("time 100", "time 221")
        self.write_records()
        with self.assertRaises(ValueError):
            self.validate()

    def test_rejects_manager_time_overrun(self):
        index = next(i for i, row in enumerate(self.records) if ": bestmove " in row["line"])
        for row in self.records[index:]:
            tick, rest = row["line"].split(" ", 1)
            row["line"] = f"{int(tick) + 121} {rest}"
            row["elapsedMs"] += 121
        self.write_records()
        with self.assertRaises(ValueError):
            self.validate()

    def test_rejects_wrong_go(self):
        index = next(i for i, row in enumerate(self.records) if ": go " in row["line"])
        self.records[index]["line"] = self.records[index]["line"].replace("go movetime 200", "go ponder movetime 200")
        self.write_records()
        with self.assertRaises(ValueError):
            self.validate()

    def test_rejects_failure_text(self):
        self.records.append({
            "elapsedMs": self.records[-1]["elapsedMs"] + 1,
            "line": "Warning: Black loses on time",
        })
        self.write_records()
        with self.assertRaises(ValueError):
            self.validate()

    def test_rejects_pgn_protocol_move_mismatch(self):
        index = next(i for i, row in enumerate(self.records) if ": bestmove " in row["line"])
        self.records[index]["line"] = self.records[index]["line"].split(": bestmove ")[0] + ": bestmove e2e4"
        self.write_records()
        with self.assertRaises(ValueError):
            self.validate()

    def test_rejects_missing_options(self):
        self.records = [row for row in self.records if "option name Hash" not in row["line"]]
        self.write_records()
        with self.assertRaisesRegex(ValueError, "Missing controlled options"):
            self.validate()

    def test_rejects_unsolicited_reply(self):
        index = next(i for i, row in enumerate(self.records) if ": go " in row["line"])
        del self.records[index]
        self.write_records()
        with self.assertRaisesRegex(ValueError, "Unsolicited bestmove"):
            self.validate()

    def test_rejects_opening_hash_tamper(self):
        with (self.directory / "openings.epd").open("a", encoding="utf-8") as stream:
            stream.write("\n")
        with self.assertRaisesRegex(ValueError, "Opening hash mismatch"):
            self.validate()

    def test_rejects_incomplete_opening_plan(self):
        (self.directory / "openings.epd").write_text("", encoding="utf-8")
        self.config["openingsSha256"] = validator.digest(self.directory / "openings.epd")
        self.write_config()
        with self.assertRaises(ValueError):
            self.validate()


if __name__ == "__main__":
    unittest.main()
