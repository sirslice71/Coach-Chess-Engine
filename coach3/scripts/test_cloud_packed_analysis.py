"""Synthetic report-only packed analysis tests. No engine commands."""
import copy
import csv
import math
from pathlib import Path
import tempfile
import unittest

import chess

import cloud_artifact_mining as mining
import cloud_packed_analysis as analysis
import test_cloud_smoke as smoke_fixtures


class PackedAnalysisTests(unittest.TestCase):
    def fixture(self):
        fixture = smoke_fixtures.SmokeValidationTests("test_valid_pair_candidate_score_and_protocol_agree")
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        return fixture

    def samples(self):
        fixture = self.fixture()
        valid = fixture.validate()
        joined, games, frames = analysis.observations(fixture.directory, valid)
        return fixture, valid, joined, games, frames

    def test_analysis_guard_accepts_only_named_new_analysis_files(self):
        mining.assert_analysis_paths([
            "coach3/scripts/cloud_packed_analysis.py",
            "coach3/scripts/test_cloud_packed_analysis.py",
        ])
        for path in ("coach3/scripts/other_analysis.py", "coach3/src/search.rs",
                     "coach3/scripts/run-cloud-smoke.ps1", "coach3/Cargo.toml"):
            with self.assertRaises(ValueError):
                mining.assert_analysis_paths([path])

    def test_join_revalidates_all_saved_legal_moves_and_history(self):
        _, _, joined, games, frames = self.samples()
        self.assertEqual(len(joined), 8)
        self.assertEqual(len(games), 2)
        self.assertEqual(len(frames), 8)
        self.assertEqual([row["gamePly"] for row in joined], [1, 2, 3, 4] * 2)
        self.assertEqual({row["pieces"] for row in joined}, {32})
        self.assertEqual({row["nodes"] for row in joined}, {123})

    def test_join_rejects_changed_validator_reply(self):
        fixture, valid, _, _, _ = self.samples()
        valid["replyObservations"][0]["uci"] = "e2e4"
        with self.assertRaises(ValueError):
            analysis.observations(fixture.directory, valid)

    def test_join_rejects_changed_completed_depth(self):
        fixture, valid, _, _, _ = self.samples()
        valid["replyObservations"][0]["info"]["depth"] = 4
        with self.assertRaises(ValueError):
            analysis.observations(fixture.directory, valid)

    def test_depth_groups_keep_empty_bins_and_every_role_observation(self):
        _, _, joined, _, _ = self.samples()
        groups = analysis.grouped_depths(joined)
        self.assertEqual(len(groups), 18)
        for role in (mining.CANDIDATE, mining.REFERENCE):
            own = [row for row in groups if row["player"] == role]
            all_rows = next(row for row in own if row["scope"] == "all")["summary"]
            self.assertEqual(all_rows["moves"], 4)
            self.assertEqual(all_rows["depthHistogram"], {3: 4})
            self.assertEqual(all_rows["depthAtLeast"]["6"], 0)
            self.assertTrue(any(row["summary"] is None for row in own))
            self.assertEqual(sum(row["summary"]["moves"] for row in own
                                 if row["scope"].startswith("pieces-") and row["summary"]), 4)
            self.assertEqual(sum(row["summary"]["moves"] for row in own
                                 if row["scope"].startswith("plies-") and row["summary"]), 4)

    def test_depth_threshold_boundaries_and_percentiles_are_exact(self):
        data = [{"depth": depth, "nodes": 100, "infoMs": 10, "managerMs": 11}
                for depth in (5, 6, 7, 8, 9, 10)]
        result = analysis.depth_summary(data)
        self.assertEqual(result["depthAtLeast"], {"6": 5, "7": 4, "8": 3, "9": 2, "10": 1})
        self.assertEqual(result["depth"]["median"], 7.5)
        self.assertEqual(result["depth"]["p10"], 5)
        self.assertEqual(result["depth"]["p90"], 10)

    def test_invalid_or_empty_descriptive_samples_fail(self):
        for values in ([], [-1], [math.nan], [math.inf], ["1"], [True]):
            with self.subTest(values=values), self.assertRaises(ValueError):
                analysis.describe(values)

    def test_shared_histories_find_exact_pair_and_depth_direction(self):
        _, _, joined, _, _ = self.samples()
        result = analysis.shared_histories(joined)
        self.assertEqual(result["matchedUniqueHistories"], 1)
        self.assertEqual(result["sameDepth"], 1)
        for row in joined:
            if row["player"] == mining.CANDIDATE:
                row["depth"] = 5
        result = analysis.shared_histories(joined)
        self.assertEqual(result["candidateDeeper"], 1)
        self.assertEqual(result["referenceDeeper"], 0)

    def test_same_fen_with_different_full_histories_is_not_matched(self):
        _, _, joined, _, _ = self.samples()
        for row in joined:
            if row["player"] == mining.CANDIDATE:
                row["command"] += " moves g1f3 g8f6 f3g1 f6g8"
        self.assertEqual(analysis.shared_histories(joined)["matchedUniqueHistories"], 0)

    def test_duplicate_shared_keys_are_excluded_explicitly(self):
        _, _, joined, _, _ = self.samples()
        joined.append(copy.deepcopy(joined[0]))
        result = analysis.shared_histories(joined)
        self.assertEqual(result["matchedUniqueHistories"], 0)
        self.assertEqual(result["duplicateSharedKeysExcluded"], 1)

    def test_shared_position_with_zero_reference_nodes_keeps_no_ratio(self):
        _, _, joined, _, _ = self.samples()
        joined[0]["nodes"] = 0
        result = analysis.shared_histories(joined)
        self.assertIsNone(result["positions"][0]["completedNodeRatio"])

    def test_shared_command_position_mismatch_fails(self):
        _, _, joined, _, _ = self.samples()
        joined[4]["fen"] = "different"
        with self.assertRaises(ValueError):
            analysis.shared_histories(joined)

    def test_exact_fingerprint_accepts_legal_pv_and_rejects_null_live_move(self):
        row = {"depth": "3", "nodes": "12", "score": "cp 0",
               "bestmove": "e2e4", "pv": "e2e4 e7e5"}
        analysis.validate_fingerprint(row, chess.Board())
        for changes in ({"bestmove": "0000", "pv": ""},
                        {"pv": "d2d4"}, {"score": "lowerbound 12"},
                        {"nodes": "-1"}, {"pv": "e2e4 e7e4"}):
            with self.assertRaises(ValueError):
                analysis.validate_fingerprint(row | changes, chess.Board())

    def profile_fixture(self):
        temp = tempfile.TemporaryDirectory(prefix="coach-packed-report-")
        self.addCleanup(temp.cleanup)
        directory = Path(temp.name)
        records = [{
            "id": "unit", "depth": "3", "nodes": "123", "score": "0",
            "bestmove": "e2e4", "pv": "e2e4", "gen_ns": "1", "eval_ns": "1",
            "order_ns": "1", "elapsed_ms": "1", "eval_calls": "10",
            "eval_computations": "10", "eval_cache_hits": "0",
            "eval_cache_misses": "0", "eval_cache_bytes": "0",
        }]
        for name in ("control", "candidate", "history-control", "history-candidate"):
            for kind in ("raw", "profile"):
                self.write_rows(directory / f"{name}-{kind}.tsv", records)
        return directory, records

    @staticmethod
    def write_rows(path, records):
        with path.open("w", encoding="utf-8", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=list(records[0]), delimiter="\t")
            writer.writeheader()
            writer.writerows(records)

    def test_packed_profile_recovery_requires_exact_non_timing_counters(self):
        directory, records = self.profile_fixture()
        result = analysis.exact_profiles(directory, expected_rows=1)
        self.assertEqual(len(result), 2)
        self.assertTrue(all(row["allNonTimingCountersIdentical"] for row in result))
        records[0]["eval_calls"] = "9"
        self.write_rows(directory / "candidate-profile.tsv", records)
        with self.assertRaises(ValueError):
            analysis.exact_profiles(directory, expected_rows=1)

    def test_plain_profile_fingerprint_mismatch_cannot_pass(self):
        directory, records = self.profile_fixture()
        records[0]["nodes"] = "124"
        self.write_rows(directory / "candidate-raw.tsv", records)
        with self.assertRaises(ValueError):
            analysis.exact_profiles(directory, expected_rows=1)

    def test_incomplete_exact_corpus_inventory_fails(self):
        with tempfile.TemporaryDirectory(prefix="coach-empty-reports-") as directory:
            with self.assertRaises(ValueError):
                analysis.gate_exact_corpora(Path(directory))


if __name__ == "__main__":
    unittest.main()
