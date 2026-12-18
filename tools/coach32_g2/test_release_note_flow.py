"""Verify the exact already-checked release kit. All publication I/O is mocked."""
import contextlib
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

ROOT = Path.cwd()
archives = list((ROOT / "kit-input").rglob("coach31-release-ready.zip"))
assert len(archives) == 1
assert hashlib.sha256(archives[0].read_bytes()).hexdigest() == "e3681e07fdc86f0e8432a881b6355f704453d6091c277505038d99402755f99e"
KIT = ROOT / "checked-release-kit"
KIT.mkdir()
with zipfile.ZipFile(archives[0]) as archive:
    for name in archive.namelist():
        assert (KIT / name).resolve().is_relative_to(KIT.resolve())
    archive.extractall(KIT)
MANIFEST = json.loads((KIT / "MANIFEST.json").read_text())
assert MANIFEST["sourceCommit"] == "8be187e301062810d0acd5d743971f54d37ff70b"
assert MANIFEST["workflowRun"] == 50344817310
spec = importlib.util.spec_from_file_location("checked_release_kit_publisher", KIT / "publish.py")
publisher = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = publisher
spec.loader.exec_module(publisher)

class NoteFlow(unittest.TestCase):
    def setUp(self):
        self.template_path = KIT / "Coach-3.1.0-release-notes.md"
        self.original_template = self.template_path.read_bytes()
        self.original_manifest = (KIT / "MANIFEST.json").read_bytes()
        self.template = self.template_path.read_text()
        self.expected = publisher.render(self.template, 800, 200, 500, 60.0, "70.4 +/- 14.0")
        self.posts, self.release_calls, self.published_bodies = [], [], []

    def fake_process(self, argv, **kwargs):
        if argv[:2] == ["gh", "api"] and argv[-1].endswith("/git/ref/tags/v3.1.0"):
            return subprocess.CompletedProcess(argv, 1, "", "HTTP 404: not found")
        if argv[:3] == ["gh", "release", "view"]:
            return subprocess.CompletedProcess(argv, 1, "", "release not found")
        raise AssertionError("Unmocked process forbidden: " + repr(argv))

    def fake_run(self, argv, **kwargs):
        if Path(argv[0]).name == "Coach-3.1.0.exe":
            self.assertEqual(kwargs["input"], "uci\nquit\n")
            return subprocess.CompletedProcess(argv, 0, "id name Coach3 3.1.0 (Coach2 port)\nuciok\n", "")
        if argv[:3] == ["gh", "release", "create"]:
            body = Path(argv[argv.index("--notes-file") + 1]).read_text()
            self.published_bodies.append(body)
            self.release_calls.append(argv)
            return subprocess.CompletedProcess(argv, 0, "MOCK ONLY: no release created\n", "")
        raise AssertionError("Unmocked command forbidden: " + repr(argv))

    def fake_json(self, args, payload=None):
        if args[:2] == ["run", "view"]:
            return {"headSha": MANIFEST["sourceCommit"], "status": "completed", "conclusion": "success"}
        if args[0] == "api" and "/branches/codex/coach3.1-release-prep" in args[-1]:
            return {"commit": {"sha": MANIFEST["sourceCommit"]}}
        if args[:3] == ["api", "--method", "POST"]:
            self.posts.append((args, payload))
            if args[-1].endswith("/git/tags"):
                self.assertEqual(payload["object"], MANIFEST["sourceCommit"])
                self.assertEqual(payload["tag"], "v3.1.0")
                return {"sha": "a" * 40}
            self.assertTrue(args[-1].endswith("/git/refs"))
            self.assertEqual(payload["ref"], "refs/tags/v3.1.0")
            return {"ref": payload["ref"]}
        raise AssertionError("Unmocked API forbidden: " + repr(args))

    @contextlib.contextmanager
    def mocked_io(self):
        with patch.object(publisher, "run", side_effect=self.fake_run), \
             patch.object(publisher, "gh_json", side_effect=self.fake_json), \
             patch.object(publisher.subprocess, "run", side_effect=self.fake_process):
            yield

    def check_originals(self):
        self.assertEqual(self.template_path.read_bytes(), self.original_template)
        self.assertEqual((KIT / "MANIFEST.json").read_bytes(), self.original_manifest)
        self.assertEqual(hashlib.sha256(self.original_template).hexdigest(), MANIFEST["notesSha256"])

    def invoke(self, publishing):
        argv = ["publish.py", "--folder", str(KIT), "--wins", "800", "--draws", "200",
                "--losses", "500", "--score", "60.0", "--elo", "70.4 +/- 14.0"]
        if publishing:
            argv += ["--publish", "--sir-approved"]
        output = io.StringIO()
        with self.mocked_io(), patch.object(sys, "argv", argv), contextlib.redirect_stdout(output):
            publisher.main()
        self.check_originals()
        return output.getvalue()

    def test_hash_is_template_not_filled_body(self):
        self.assertNotEqual(hashlib.sha256(self.expected.encode()).hexdigest(), MANIFEST["notesSha256"])
        with self.mocked_io():
            manifest, exe, template = publisher.artifact(KIT)
        self.assertEqual(template, self.template)
        self.check_originals()

    def test_filled_preview_passes_without_changing_template(self):
        output = self.invoke(False)
        self.assertIn("PLAN ONLY", output)
        self.assertIn("800-200-500", output)
        self.assertNotIn("{{KS60_", output)
        self.assertEqual(self.posts, [])
        self.assertEqual(self.release_calls, [])

    def test_filled_mock_publication_passes_template_hash_check(self):
        output = self.invoke(True)
        self.assertIn("MOCK ONLY", output)
        self.assertEqual(len(self.posts), 2)
        self.assertEqual(len(self.release_calls), 1)
        self.assertEqual(self.published_bodies, [self.expected])
        self.assertNotIn("{{KS60_", self.published_bodies[0])

    def test_manual_template_edit_fails_closed(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            for source in KIT.iterdir():
                if source.is_file():
                    shutil.copy2(source, folder / source.name)
            (folder / self.template_path.name).write_text(self.expected)
            with self.mocked_io():
                with self.assertRaisesRegex(ValueError, "Note template changed"):
                    publisher.artifact(folder)
        self.check_originals()

if __name__ == "__main__":
    suite = unittest.TestSuite()
    suite.addTests(unittest.defaultTestLoader.loadTestsFromModule(publisher))
    suite.addTests(unittest.defaultTestLoader.loadTestsFromTestCase(NoteFlow))
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    if not result.wasSuccessful():
        raise SystemExit(1)
    print("NOTE_HASH_CONTRACT PASS: exact kit, template SHA before render; filled preview and mocked publication succeed; original files unchanged. No live publication I/O.")
