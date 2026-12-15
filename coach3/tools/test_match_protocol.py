"""Synthetic protocol-audit checks. No engines are executed."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

class ProtocolAuditTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.run = Path(self.temporary.name)
        binary = self.run / "not-executable.dat"
        binary.write_bytes(b"Hash fixture only, never executed.")
        digest = hashlib.sha256(binary.read_bytes()).hexdigest()
        config = {"concurrency": 1, "debugProtocol": True, "games": 2, "pairs": 1,
                  "timeMarginMs": 100}
        for role in ("reference", "candidate"):
            config[role] = str(binary)
            config[role + "Sha256"] = digest
        (self.run / "config.json").write_text(json.dumps(config))
        (self.run / "completion.json").write_text(json.dumps(
            {"exitCode": 0, "artifactValidation": "passed"}))
        games = []
        self.lines = []
        for number, (white, black) in enumerate(
            (("Reference Coach3", "Candidate Coach3"),
             ("Candidate Coach3", "Reference Coach3")), 1
        ):
            games.append(f'[White "{white}"]\n[Black "{black}"]\n'
                         '[Result "1/2-1/2"]\n\n1. e4 1/2-1/2\n\n')
            self.lines.extend([
                f"Started game {number} of 2 ({white} vs {black})",
                f"{number * 1000} >{white}(0): go movetime 1000",
                f"{number * 1000 + 975} <{white}(0): bestmove e2e4",
                f"Finished game {number} ({white} vs {black}): 1/2-1/2 {{Draw by adjudication: maximal game length}}",
            ])
        (self.run / "match.pgn").write_text("".join(games))

    def invoke(self):
        with (self.run / "protocol.jsonl").open("w") as stream:
            for index, line in enumerate(self.lines):
                stream.write(json.dumps({"elapsedMs": index * 1000, "line": line}) + "\n")
        script = Path(__file__).with_name("summarize-match-protocol.py")
        return subprocess.run([sys.executable, "-B", str(script), "--run", str(self.run),
                               "--output", str(self.run / "audit")],
                              capture_output=True, text=True, timeout=10)

    def rejected(self, text):
        result = self.invoke()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(text, result.stderr)
        self.assertFalse((self.run / "audit").exists())

    def test_valid_paired_fixture(self):
        result = self.invoke()
        self.assertEqual(result.returncode, 0, result.stderr)
        summary = json.loads(result.stdout)
        self.assertEqual(summary["matched_legal_replies"], 2)
        self.assertEqual(summary["draws"], 2)
        self.assertEqual(summary["unique_openings"], 1)
        self.assertEqual(summary["response_times"]["candidate"]["max_ms"], 975)

    def test_wrong_bestmove_rejected(self):
        self.lines[2] = self.lines[2].replace("e2e4", "e2e3")
        self.rejected("PGN/protocol mismatch")

    def test_missing_reply_rejected(self):
        self.lines.pop(2)
        self.rejected("unresolved search")

    def test_overlapping_go_rejected(self):
        self.lines.insert(2, self.lines[1])
        self.rejected("overlapping go")

    def test_wrong_result_rejected(self):
        self.lines[3] = self.lines[3].replace("1/2-1/2", "1-0")
        self.rejected("result mismatch")

    def test_incomplete_transcript_rejected(self):
        self.lines.pop()
        self.rejected("Incomplete game/search transcript")

    def test_changed_binary_rejected(self):
        (self.run / "not-executable.dat").write_bytes(b"changed")
        self.rejected("Played binary changed")


if __name__ == "__main__":
    unittest.main()
