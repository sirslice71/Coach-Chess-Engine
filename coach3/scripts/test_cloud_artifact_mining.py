"""Synthetic report/mining tests. No engine subprocesses or matches."""
import copy
import csv
import json
from pathlib import Path
import tempfile
import unittest

import chess
import chess.pgn

import cloud_artifact_mining as mining
import test_cloud_smoke as smoke_fixtures


class MiningTests(unittest.TestCase):
    def test_analysis_guard_allows_only_new_analysis_tools_and_coach_docs(self):
        mining.assert_analysis_paths([
            ".github/workflows/coach3-checks.yml",
            "coach3/scripts/cloud_artifact_mining.py",
            "coach3/scripts/test_cloud_artifact_mining.py",
            "coach3/ARTIFACT-MINING.md",
            "coach3/evidence/example.json",
        ])
        for path in [
            "coach3/src/search.rs", "coach3/Cargo.toml", "coach3/Cargo.lock",
            "coach3/tests/uci.rs", "coach3/scripts/verify.ps1", "README.md",
            "js/uci/uciengine.js", "../coach3/notes.md", "coach3/../README.md",
            "coach3//notes.md", "coach3/./notes.md", "coach3/evidence/x\\..\\x.json",
            "coach3/evidence/x:stream.json", "coach3/.git/config.md", "/coach3/x.md",
        ]:
            with self.subTest(path=path), self.assertRaises(ValueError):
                mining.assert_analysis_paths([path])
        with self.assertRaises(ValueError):
            mining.assert_analysis_paths([])
        # With --no-renames both old and new names are checked.
        with self.assertRaises(ValueError):
            mining.assert_analysis_paths(["coach3/src/search.rs", "coach3/notes.md"])

    def fixture(self):
        fixture = smoke_fixtures.SmokeValidationTests("test_valid_pair_candidate_score_and_protocol_agree")
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        return fixture

    def test_existing_legal_pair_is_revalidated_without_engines(self):
        fixture = self.fixture()
        result = mining.smoke_mining(fixture.directory, pairs=1, max_moves=2)
        self.assertEqual(result["validation"]["legalProtocolMoves"], 8)
        self.assertEqual(result["validation"]["candidateScorePercent"], 75)
        self.assertEqual(result["cleanLosses"]["selected"], [])
        self.assertEqual(sum(row["searches"] for row in result["rootStability"]), 16)

    def test_invalid_protocol_cannot_be_mined_as_valid_data(self):
        fixture = self.fixture()
        fixture.records.pop()
        fixture.write_records()
        with self.assertRaises(ValueError):
            mining.smoke_mining(fixture.directory, pairs=1, max_moves=2)

    def test_duplicate_completed_depth_is_rejected(self):
        fixture = self.fixture()
        index = next(i for i, row in enumerate(fixture.records) if "info depth" in row["line"])
        fixture.records.insert(index, copy.deepcopy(fixture.records[index]))
        fixture.write_records()
        with self.assertRaisesRegex(ValueError, "Non-increasing"):
            mining.protocol_frames(fixture.directory / "protocol.jsonl")

    def test_root_band_partitions_separate_mate_gaps_and_pv_changes(self):
        def row(depth, kind, value, first="e2e4", bound=False):
            return {"depth": depth, "kind": kind, "value": value, "first": first, "bound": bound}

        frames = [
            {"player": mining.CANDIDATE, "iterations": [
                row(1, "cp", 10), row(2, "cp", 40, "d2d4"), row(3, "mate", 2)
            ]},
            {"player": mining.CANDIDATE, "iterations": [
                row(4, "cp", 0), row(6, "cp", 20)
            ]},
        ]
        reports = mining.root_stability(frames)
        all_depths = next(row for row in reports if row["player"] == mining.CANDIDATE and row["scope"] == "all-depths")
        self.assertEqual(all_depths["transitions"], 3)
        self.assertEqual(all_depths["exactCpTransitions"], 1)
        self.assertEqual(all_depths["mateTransitions"], 1)
        self.assertEqual(all_depths["gapTransitions"], 1)
        self.assertEqual(all_depths["rootPvFirstMoveChanges"], 1)
        self.assertEqual(all_depths["medianAbsCpChange"], 30)
        self.assertEqual([row["wouldEscape"] for row in all_depths["bands"]], [1, 0])
        late = next(row for row in reports if row["player"] == mining.CANDIDATE and row["scope"] == "depth5plus")
        self.assertEqual(late["exactCpTransitions"], 0)
        self.assertIsNone(late["bands"][0]["escapePercent"])

    def test_bound_rows_and_missing_pvs_are_not_hidden(self):
        frames = [{"player": mining.CANDIDATE, "iterations": [
            {"depth": 4, "kind": "cp", "value": 0, "bound": False, "first": None},
            {"depth": 5, "kind": "cp", "value": 5, "bound": False, "first": "e2e4"},
            {"depth": 6, "kind": "cp", "value": 10, "bound": True, "first": "e2e4"},
        ]}]
        late = mining.root_stability(frames)[3]
        self.assertEqual(late["scope"], "depth5plus")
        self.assertEqual(late["exactCpTransitions"], 1)
        self.assertEqual(late["boundTransitions"], 1)
        self.assertEqual(late["cpTransitionsMissingPv"], 1)

    def cache_fixture(self):
        temp = tempfile.TemporaryDirectory(prefix="coach-report-cache-")
        self.addCleanup(temp.cleanup)
        directory = Path(temp.name)
        rows = []
        for number in range(2):
            rows.append({
                "id": f"position-{number}", "depth": "5", "nodes": "123", "score": "0",
                "bestmove": "e2e4", "pv": "e2e4", "gen_calls": "124",
                "gen_ns": "1", "eval_ns": "1", "order_ns": "1", "elapsed_ms": "1",
                "eval_calls": "100", "eval_computations": "100", "eval_cache_hits": "0",
                "eval_cache_misses": "0", "eval_cache_bytes": "0",
            })
        candidate = copy.deepcopy(rows)
        for row in candidate:
            row.update(eval_computations="60", eval_cache_hits="40",
                       eval_cache_misses="60", eval_cache_bytes=str(8192 * 80))
        for name, values in (("control", rows), ("candidate", candidate),
                             ("history-control", rows), ("history-candidate", candidate)):
            self.write_profile(directory / f"{name}-profile.tsv", values)
        return directory, rows, candidate

    @staticmethod
    def write_profile(path, rows):
        with path.open("w", encoding="utf-8", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=list(rows[0]), delimiter="\t")
            writer.writeheader()
            writer.writerows(rows)

    def test_cache_recovery_records_actual_bytes_and_all_rows(self):
        directory, _, _ = self.cache_fixture()
        report = mining.cache_profiles(directory, expected_rows=2)
        self.assertEqual(report["actualTableBytes"], 655360)
        self.assertEqual(report["actualEntryBytes"], 80)
        self.assertEqual(report["comparisons"][0]["totals"]["requests"], 200)
        self.assertEqual(report["comparisons"][0]["totals"]["hits"], 80)
        self.assertEqual(len(report["comparisons"][0]["positions"]), 2)

    def test_cache_recovery_rejects_changed_fingerprints_partitions_and_memory(self):
        directory, _, original = self.cache_fixture()
        for key, value in (("score", "1"), ("nodes", "124"), ("eval_computations", "61"),
                           ("eval_cache_misses", "61"), ("eval_cache_bytes", "0"),
                           ("eval_cache_bytes", "1048577"), ("eval_cache_hits", "NaN")):
            rows = copy.deepcopy(original)
            rows[0][key] = value
            self.write_profile(directory / "candidate-profile.tsv", rows)
            with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                mining.cache_profiles(directory, expected_rows=2)

    def test_profile_reader_rejects_duplicate_ids_or_missing_headers(self):
        directory, rows, _ = self.cache_fixture()
        rows[1]["id"] = rows[0]["id"]
        self.write_profile(directory / "control-profile.tsv", rows)
        with self.assertRaises(ValueError):
            mining.cache_profiles(directory, expected_rows=2)
        (directory / "control-profile.tsv").write_text("id\tid\nx\tx\n", encoding="utf-8")
        with self.assertRaises(ValueError):
            mining.cache_profiles(directory, expected_rows=2)

    def test_manifest_lineage_must_match_completed_frozen_context(self):
        temp = tempfile.TemporaryDirectory(prefix="coach-report-manifest-")
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        manifest = {
            "sourceCommit": "frozen", "experimentalFeature": "treatment", "exactComparisons": 992,
            "defaultFeatures": [], "normalizedBuildPath": True, "timingEligible": False,
        }
        (root / "status.txt").write_text("PASS: full gates", encoding="utf-8")
        path = root / "manifest.json"
        path.write_text(json.dumps(manifest), encoding="utf-8")
        mining.verify_manifest(path, "frozen", "treatment")
        for key, value in (("sourceCommit", "wrong"), ("experimentalFeature", "other"),
                           ("exactComparisons", 0), ("defaultFeatures", ["x"]),
                           ("normalizedBuildPath", False), ("timingEligible", True)):
            bad = copy.deepcopy(manifest)
            bad[key] = value
            path.write_text(json.dumps(bad), encoding="utf-8")
            with self.subTest(key=key), self.assertRaises(ValueError):
                mining.verify_manifest(path, "frozen", "treatment")

    def loss_frames(self):
        # Selection-only fixture, not a claimed completed match.
        game = chess.pgn.Game()
        game.headers.update(White=mining.REFERENCE, Black=mining.CANDIDATE, Result="1-0")
        board, node, frames = game.board(), game, []
        moves = ["g1f3", "g8f6", "f3g1", "f6g8"] * 5
        for ply, text in enumerate(moves, 1):
            value = -200 if ply == 16 else -400 if ply == 18 else -450 if ply == 20 else 0
            frames.append({
                "player": mining.REFERENCE if board.turn else mining.CANDIDATE,
                "fen": board.fen(), "positionCommand": f"position fen {board.fen()}",
                "bestmove": text,
                "iterations": [{"depth": 6, "kind": "cp", "value": value, "bound": False, "first": text}],
            })
            move = board.parse_uci(text)
            node = node.add_variation(move)
            board.push(move)
        return [game], frames

    def test_loss_selection_is_fixed_clean_and_one_per_game(self):
        games, frames = self.loss_frames()
        result = mining.clean_loss_positions(games, frames)
        self.assertEqual(result["eligibleDrops"], 2)
        self.assertEqual(len(result["selected"]), 1)
        self.assertEqual(result["selected"][0]["gamePly"], 16)
        self.assertEqual(result["selected"][0]["dropCp"], 200)
        self.assertIn("position fen ", result["selected"][0]["positionCommand"])

    def test_loss_selection_excludes_shallow_mate_and_outside_band(self):
        games, original = self.loss_frames()
        for change in ({"depth": 4}, {"kind": "mate"}, {"value": -1200}):
            frames = copy.deepcopy(original)
            frames[15]["iterations"][-1].update(change)
            self.assertEqual(mining.clean_loss_positions(games, frames)["selected"], [])


if __name__ == "__main__":
    unittest.main()
