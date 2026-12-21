"""Frozen-fixture regression tests only: no engines, builds or games."""
import contextlib
import io
from pathlib import Path
import shutil
import tempfile
import unittest
from unittest.mock import patch

import verify


class FixtureTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="coach-history-fixture-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.search = self.root / "coach3/reference-inputs/coach2-search-jobs.tsv"
        self.rc = self.root / ".history-rc-fixtures/coach3/reference-inputs/coach31-sts20.json"
        for dest, source in (
            (self.search, verify.ROOT / "coach3/reference-inputs/coach2-search-jobs.tsv"),
            (self.rc, verify.ROOT / ".history-rc-fixtures/coach3/reference-inputs/coach31-sts20.json"),
        ):
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, dest)

    def test_separate_frozen_fixture_builds_search37_and_rc57(self):
        with patch.object(verify, "ROOT", self.root):
            native, rc = verify.cases()
        self.assertEqual(len(native), 37)
        self.assertEqual(len(rc), 57)
        self.assertFalse((self.root / "coach3/reference-inputs/coach31-sts20.json").exists())

    def test_preflight_never_builds_downloads_or_searches(self):
        output = io.StringIO()
        with patch.object(verify, "ROOT", self.root), patch.object(verify, "build") as build, \
                patch.object(verify, "published_net") as download, contextlib.redirect_stdout(output):
            verify.main(check_only=True)
        build.assert_not_called()
        download.assert_not_called()
        self.assertIn("HISTORY_FIXTURES PASS: search37=37, RC57=57", output.getvalue())

    def test_missing_frozen_fixture_fails_before_build_even_with_stale_branch_copy(self):
        shutil.copyfile(self.rc, self.search.parent / "coach31-sts20.json")
        self.rc.unlink()
        out = self.root / "must-not-create"
        with patch.object(verify, "ROOT", self.root), patch.object(verify, "OUT", out), \
                patch.object(verify, "build") as build, patch.object(verify, "published_net") as download:
            with self.assertRaisesRegex(FileNotFoundError, "separate .*history-rc-fixtures checkout"):
                verify.main()
        build.assert_not_called()
        download.assert_not_called()
        self.assertFalse(out.exists())


if __name__ == "__main__":
    unittest.main()
