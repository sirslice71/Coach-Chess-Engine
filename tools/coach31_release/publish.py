"""Future publisher: inert unless --publish AND --sir-approved are supplied."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import tempfile
import unittest
from unittest.mock import patch

REPO = "sirslice71/Coach-Chess-Engine"
VERSION = "3.1.0"
TAG = "v" + VERSION
MARKERS = {"{{KS60_WDL}}", "{{KS60_SCORE}}", "{{KS60_ELO}}"}
BASE = "dca6839392a6521b7975cacc4c9b3629dd5a624d"

def run(argv, **kwargs):
    return subprocess.run(argv, check=True, capture_output=True, text=True, **kwargs)

def gh_json(args, payload=None):
    command = ["gh", *args]
    if payload is not None:
        command += ["--input", "-"]
    return json.loads(run(command, input=None if payload is None else json.dumps(payload)).stdout)

def validate_result(wins, draws, losses, score, elo):
    if any(not isinstance(n, int) or n < 0 for n in (wins, draws, losses)):
        raise ValueError("W-D-L must be non-negative integers")
    if wins + draws + losses != 1500:
        raise ValueError("KS 60+0.6 result must contain exactly 1500 games")
    if 2 * wins + draws <= 1500:
        raise ValueError("Computed W-D-L points must exceed 750 out of 1500")
    calculated = 100 * (wins + draws / 2) / 1500
    if not math.isfinite(score) or not 0 <= score <= 100 or abs(calculated - score) > 0.0051:
        raise ValueError("KS must PASS above 50%, with score consistent with W-D-L")
    match = re.fullmatch(r"([+-]?\d+(?:\.\d+)?)\s*\+/-\s*(\d+(?:\.\d+)?)", elo)
    if (not match or not all(math.isfinite(float(value)) for value in match.groups())
            or float(match[1]) <= 0 or float(match[2]) < 0):
        raise ValueError("Elo needs a positive estimate and error margin, e.g. 20.0 +/- 14.0")
    return calculated

def render(template, wins, draws, losses, score, elo):
    validate_result(wins, draws, losses, score, elo)
    if set(re.findall(r"\{\{[^}]+\}\}", template)) != MARKERS:
        raise ValueError("Only the three reviewed KS60 placeholders are permitted")
    result = template.replace("{{KS60_WDL}}", f"{wins}-{draws}-{losses}")
    result = result.replace("{{KS60_SCORE}}", f"{score:.2f}%").replace("{{KS60_ELO}}", elo)
    assert "{{" not in result
    return result

def artifact(folder):
    manifest = json.loads((folder / "MANIFEST.json").read_text())
    if manifest["repository"] != REPO or manifest["version"] != VERSION or manifest["baseRC"] != BASE:
        raise ValueError("Wrong repository, version or frozen RC")
    if not re.fullmatch("[0-9a-f]{40}", manifest["sourceCommit"]):
        raise ValueError("Invalid source commit")
    exe, notes = folder / "Coach-3.1.0.exe", folder / "Coach-3.1.0-release-notes.md"
    if hashlib.sha256(exe.read_bytes()).hexdigest() != manifest["exeSha256"]:
        raise ValueError("Executable SHA-256 mismatch")
    if hashlib.sha256(notes.read_bytes()).hexdigest() != manifest["notesSha256"]:
        raise ValueError("Note template changed; rebuild/review first")
    if set(re.findall(r"\{\{[^}]+\}\}", notes.read_text())) != MARKERS:
        raise ValueError("Unexpected or missing note placeholders")
    for name in ("LICENSE", "COZY-CHESS-LICENSE.txt"):
        if hashlib.sha256((folder / name).read_bytes()).hexdigest() != manifest["licenseFiles"][name]:
            raise ValueError("License notice missing or changed: " + name)
    observed = run([str(exe.resolve())], input="uci\nquit\n", timeout=30).stdout.splitlines()
    if "id name Coach3 3.1.0 (Coach2 port)" not in observed or "uciok" not in observed:
        raise ValueError("Wrong UCI identity or broken executable")
    return manifest, exe, notes.read_text()

def verify_green(manifest):
    result = gh_json(["run", "view", str(manifest["workflowRun"]), "--repo", REPO,
                      "--json", "headSha,status,conclusion"])
    if result != {"headSha": manifest["sourceCommit"], "status": "completed", "conclusion": "success"}:
        raise ValueError("Exact source build/test workflow is not green")
    branch = gh_json(["api", "repos/" + REPO + "/branches/codex/coach3.1-release-prep"])
    if branch["commit"]["sha"] != manifest["sourceCommit"]:
        raise ValueError("Release-prep moved after this artifact; rebuild before publishing")

def existing_tag_target():
    attempt = subprocess.run(["gh", "api", "repos/" + REPO + "/git/ref/tags/" + TAG],
                             capture_output=True, text=True)
    if attempt.returncode:
        if "404" in attempt.stderr:
            return None
        raise RuntimeError(attempt.stderr)
    obj = json.loads(attempt.stdout)["object"]
    for _ in range(4):
        if obj["type"] == "commit":
            return obj["sha"]
        if obj["type"] != "tag":
            break
        obj = gh_json(["api", "repos/" + REPO + "/git/tags/" + obj["sha"]])["object"]
    raise ValueError("Tag does not resolve to a commit")

def publish(manifest, exe, notes, approved):
    if not approved:
        raise ValueError("Sir's explicit approval is mandatory")
    verify_green(manifest)
    target = existing_tag_target()
    if target is not None and target != manifest["sourceCommit"]:
        raise ValueError("Existing v3.1.0 points elsewhere; never move it")
    existing = subprocess.run(["gh", "release", "view", TAG, "--repo", REPO, "--json", "url"],
                              capture_output=True, text=True)
    if existing.returncode == 0:
        raise ValueError("Release exists; no release or asset will be overwritten")
    if "not found" not in existing.stderr.lower() and "404" not in existing.stderr:
        raise RuntimeError(existing.stderr)
    if target is None:
        tagged = gh_json(["api", "--method", "POST", "repos/" + REPO + "/git/tags"],
                         {"tag": TAG, "message": "Coach 3.1.0", "object": manifest["sourceCommit"], "type": "commit"})
        gh_json(["api", "--method", "POST", "repos/" + REPO + "/git/refs"],
                {"ref": "refs/tags/" + TAG, "sha": tagged["sha"]})
    with tempfile.TemporaryDirectory(prefix="coach31-publish-") as folder:
        path = Path(folder) / "notes.md"
        path.write_text(notes, encoding="utf-8")
        done = run(["gh", "release", "create", TAG, str(exe.resolve()),
                    str(exe.parent / "LICENSE"), str(exe.parent / "COZY-CHESS-LICENSE.txt"), "--repo", REPO,
                    "--verify-tag", "--title", "Coach 3.1.0", "--notes-file", str(path)])
        print(done.stdout)
    print("SHA-256: " + manifest["exeSha256"])

class PublisherChecks(unittest.TestCase):
    def test_pass_and_render(self):
        template = "W-D-L {{KS60_WDL}}; {{KS60_SCORE}}; {{KS60_ELO}}"
        self.assertEqual(render(template, 800, 200, 500, 60.0, "70.4 +/- 14.0"),
                         "W-D-L 800-200-500; 60.00%; 70.4 +/- 14.0")
    def test_near_miss_reject_and_wrong_count(self):
        for values in [(700, 100, 700, 50.0), (700, 50, 750, 48.33), (800, 200, 499, 60.0)]:
            with self.assertRaises(ValueError):
                validate_result(*values, "20.0 +/- 14.0")
    def test_bad_score_or_elo(self):
        for score, elo in [(59.0, "70.4 +/- 14.0"), (60.0, "-5 +/- 14"), (60.0, "unknown")]:
            with self.assertRaises(ValueError):
                validate_result(800, 200, 500, score, elo)

    def test_computed_points_not_rounded_or_typed_score_decide_pass(self):
        for w, d, l, typed in [(500,500,500,50.001), (0,1500,0,50.005), (499,502,499,50.0001)]:
            with self.assertRaises(ValueError):
                validate_result(w,d,l,typed,"1.0 +/- 14.0")
        self.assertGreater(validate_result(501,499,500,50.03,"1.0 +/- 14.0"),50)
        with self.assertRaises(ValueError):
            validate_result(10,0,0,100.0,"100 +/- 1")

    def test_unknown_placeholder(self):
        with self.assertRaises(ValueError):
            render("{{OTHER}}", 800, 200, 500, 60.0, "70.4 +/- 14.0")
    def test_no_approval_no_remote_write(self):
        with patch(__name__ + ".gh_json") as remote:
            with self.assertRaises(ValueError):
                publish({}, Path("unused"), "unused", False)
            remote.assert_not_called()

    def test_failed_ci_and_moved_branch_block(self):
        manifest = {"workflowRun": 1, "sourceCommit": "a" * 40}
        for replies in [
            [{"headSha": "a" * 40, "status": "completed", "conclusion": "failure"}],
            [{"headSha": "a" * 40, "status": "completed", "conclusion": "success"},
             {"commit": {"sha": "b" * 40}}],
        ]:
            with patch(__name__ + ".gh_json", side_effect=replies):
                with self.assertRaises(ValueError):
                    verify_green(manifest)

    def test_existing_tag_is_never_moved(self):
        manifest = {"sourceCommit": "a" * 40}
        with patch(__name__ + ".verify_green"), patch(__name__ + ".existing_tag_target", return_value="b" * 40):
            with patch("subprocess.run") as external:
                with self.assertRaises(ValueError):
                    publish(manifest, Path("unused"), "unused", True)
                external.assert_not_called()

    def test_existing_release_is_never_overwritten(self):
        manifest = {"sourceCommit": "a" * 40}
        done = subprocess.CompletedProcess([], 0, '{"url":"already exists"}', "")
        with patch(__name__ + ".verify_green"), patch(__name__ + ".existing_tag_target", return_value="a" * 40):
            with patch("subprocess.run", return_value=done), patch(__name__ + ".gh_json") as remote:
                with self.assertRaises(ValueError):
                    publish(manifest, Path("unused"), "unused", True)
                remote.assert_not_called()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--check", action="store_true", help="artifact check only; no remote reads/writes")
    parser.add_argument("--folder", type=Path, default=Path(__file__).resolve().parent)
    parser.add_argument("--wins", type=int)
    parser.add_argument("--draws", type=int)
    parser.add_argument("--losses", type=int)
    parser.add_argument("--score", type=float)
    parser.add_argument("--elo")
    parser.add_argument("--publish", action="store_true")
    parser.add_argument("--sir-approved", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        unittest.main(argv=[__file__])
        return
    manifest, exe, template = artifact(args.folder.resolve())
    if args.check:
        if args.publish:
            parser.error("--check cannot publish")
        print("Artifact hash, UCI 3.1.0 and notes PASS; no remote writes.")
        return
    if any(value is None for value in [args.wins, args.draws, args.losses, args.score, args.elo]):
        parser.error("Supply Sir's actual KS60 W-D-L, score and Elo/error margin")
    notes = render(template, args.wins, args.draws, args.losses, args.score, args.elo)
    if not args.publish:
        print("PLAN ONLY: " + TAG + " at " + manifest["sourceCommit"] + "; SHA-256 " + manifest["exeSha256"])
        print(notes)
        return
    if not args.sir_approved:
        parser.error("--publish also requires --sir-approved after explicit authorization")
    publish(manifest, exe, notes, True)

if __name__ == "__main__":
    main()
