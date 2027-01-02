"""Disposable Windows fixtures. Original controller and stub launcher."""
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest.mock import patch
import json
import shutil
import unittest
import controller as c
import handoff

HERE = Path(__file__).resolve().parent


class Cut(Exception):
    pass


class Return(unittest.TestCase):
    def fixture(self, promoted):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        home = Path(tmp.name)
        repo, data, shared = home/"rotation", home/"data", home/"best/coach4/pack"
        folder = repo/"coach4/loop"
        folder.mkdir(parents=True)
        for name in ("controller.py","pentanomial.py"):
            shutil.copy(HERE/name,folder)
        shared.mkdir(parents=True)
        net = shared/"base"
        net.write_text("base")
        handoff.BASE = c.digest(net)[:8]
        config = folder/"loop-config-rotation3.json"
        cfg = c.read(HERE/"loop-config.json")
        cfg.update(dataRoot=str(data),worktree=str(repo),bestWorktree=str(home/"best"),
                   recipes=cfg["recipes"][:1],releaseNet="base",releaseSha256=c.digest(net))
        c.atomic(config,cfg)
        loop = c.Loop(SimpleNamespace(config=config,approved=True))
        loop.root.mkdir(parents=True)
        loop.best.write_text(str(net))
        loop.new_cycle(20)
        loop.run.mkdir(parents=True)
        (loop.run/"snapshot").write_text("old")
        for suffix in (".pgn",".pgn.pending.json",".pgn.state.json"):
            loop.run.with_suffix(suffix).write_text("fixture")
        for path in (loop.stop,loop.run/"STOP",loop.root/"loop.lock",shared/"history-sprt.lock"):
            path.touch()
        candidate = shared/"new"
        candidate.write_text("new")
        if promoted:
            loop.best.write_text(str(candidate))
        trial = data/"coach4-lc0-train"
        trial.mkdir()
        state = dict(stage="done",cycle=161719,promoted=promoted,bestSha=c.digest(net),
                     candidateSha=c.digest(candidate),winner="lc0" if promoted else None)
        for f in (loop.state,loop.backup):
            c.atomic(trial/f.name,dict(state,checksum=loop.checksum(state)))
        def launch(apply=True, step=lambda name: None):
            return handoff.main(apply, repo, data, shared, step)
        return loop, launch

    @patch("handoff.subprocess.call")
    def test_boundaries(self, call):
        for promote in (False,True):
            l, run = self.fixture(promote)
            snapshot = lambda: {p:p.read_bytes() for p in l.data.parent.rglob("*") if p.is_file()}
            original = snapshot()
            run(False)
            self.assertEqual(original,snapshot())
            steps = []
            run(step=steps.append)
            for cut in steps:
                l, run = self.fixture(promote)
                before = l.state.read_bytes()
                def interrupt(name):
                    if name == cut:
                        raise Cut
                with self.assertRaises(Cut):
                    run(step=interrupt)
                run()
                self.assertEqual(l.state.read_bytes(),l.backup.read_bytes())
                self.assertEqual(c.read(l.state)["bestSha"],l.best_net()[1])
                self.assertFalse(l.stop.exists() or (l.run/"STOP").exists())
                archive = l.data/"coach4-trial-handoff/cycle-20"
                if promote:
                    self.assertEqual((archive/l.state.name).read_bytes(),before)
                    self.assertEqual((archive/l.run.name/"snapshot").read_text(),"old")
                    self.assertEqual(len(list(archive.glob("*.pgn*"))),3)
                    self.assertFalse(l.run.exists())
                else:
                    self.assertEqual(l.state.read_bytes(),before)
                    self.assertTrue(l.run.exists())
                self.assertEqual(call.call_args.args[0][-1],str(l.args.config))

    @patch("handoff.subprocess.call")
    def test_split_journal(self, call):
        l, run = self.fixture(True)
        before = l.state.read_bytes()
        run()
        archive = l.data/"coach4-trial-handoff/cycle-20"
        (archive/"ready.json").unlink()
        l.state.write_bytes(before)
        run()
        self.assertEqual(l.state.read_bytes(),l.backup.read_bytes())
        self.assertEqual(c.read(l.state)["bestSha"],l.best_net()[1])

    @patch("handoff.subprocess.call")
    def test_refusals(self, call):
        for case in ("config","cycle","stage","stop","trial","best","loop","shared"):
            l, run = self.fixture(False)
            if case in ("loop","shared"):
                with c.lock(l.root/"loop.lock" if case=="loop" else l.shared/"history-sprt.lock"):
                    with self.assertRaises(OSError):
                        run()
                continue
            if case=="config":
                l.args.config.write_text(l.args.config.read_text()+" ")
            elif case=="stop":
                l.stop.write_text("another owner")
            elif case=="best":
                l.best.write_text(str(l.shared/"new"))
            elif case=="trial":
                for f in (l.state,l.backup):
                    path = l.data/"coach4-lc0-train"/f.name
                    doc = c.read(path)
                    doc.pop("checksum")
                    doc["stage"]="train"
                    c.atomic(path,dict(doc,checksum=l.checksum(doc)))
            else:
                l.s[case] = 19 if case=="cycle" else "train"
                l.save()
            with self.assertRaises(ValueError):
                run()
            self.assertTrue(l.stop.exists())
        call.assert_not_called()


if __name__ == "__main__":
    unittest.main()
