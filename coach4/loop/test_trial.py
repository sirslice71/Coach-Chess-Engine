"""Windows offline trial fixtures. No CUDA, engine or user data."""
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
from unittest.mock import patch

import lc0_trial as trial
from test_loop import Fixture, write, sha, SHELL
from test_labels import Labels
from controller import read, Loop


def fixture(root):
    Fixture(root)
    write(root/"trial", "yes")
    data = root/"data"
    cfg = read(trial.HERE/"trial.json")
    cfg.update(dataRoot=str(data), worktree=str(root), bestWorktree=str(root/"shared"), minFreeGB=0)
    write(root/"trial.json", cfg)
    args = SimpleNamespace(shell=SHELL, approved=True, config=root/"trial.json", wait=False)
    t = trial.Trial(args)
    t.root.mkdir()
    write(data/"coach4-loop/loop-state.json", "paused cycle 20")
    write(t.trainer, "trainer")
    write(t.shared/"fastchess.exe", "fake")
    for month in ("01-jan","02-feb"):
        write(data/f"test80-2024-{month}-2tb7p.min-v2.v6.binpack", "synthetic")
    cp = data/"finetune-tests/original"
    for f in ("raw.bin","optimiser_state/weights.bin","optimiser_state/momentum.bin",
              "optimiser_state/velocity.bin","quantised.bin"):
        write(cp/f, "best")
    write(cp/"shape.json",dict(quantised_sha256=sha(cp/"quantised.bin")))
    write(cp/"complete.json",{str(f.relative_to(cp)):sha(f) for f in cp.rglob("*") if f.is_file()})
    for cycle in trial.CYCLES:
        fake = Labels()
        fake.setUp()
        try:
            fake.src = data/f"selfplay-relabel/run-loop-{cycle:06}-ft3-leela-v2-raw400"
            fake.out = data/"selfplay-lc0"
            write(fake.src/"metadata.json", dict(fake.meta, dataset_id=str(cycle)))
            write(fake.src/"COMPLETE", "ok")
            write(fake.src/"games-00.tsv", "games")
            fake.fixture(200)
            fake.rewrite(lambda fens, n: [.1]*len(fens))
            meta = fake.out/fake.src.name/"metadata.json"
            doc = read(meta)
            doc["lc0"].update(lc0Sha256=trial.ENGINE,netSha256=trial.NET)
            write(meta, doc)
        finally:
            fake.doCleanups()
    return t


class Cut(Exception):
    pass


def scenario(root, reject):
    t = fixture(root)
    marker = t.labels()[-1]/"COMPLETE"
    marker.unlink()
    try:
        t.launch()
        raise AssertionError("missing label accepted")
    except ValueError as exc:
        assert "19" in str(exc)
    marker.touch()
    folder = marker.parent
    pending = folder.with_suffix(".pending")
    folder.rename(pending)
    t.args.wait = True
    with patch.object(trial.time, "sleep", side_effect=Cut):
        try:
            t.launch()
            raise AssertionError("should wait for publication")
        except Cut:
            pass
    pending.rename(folder)
    assert not (root/"calls").exists()
    if reject:
        write(root/"reject","yes")
    commands = []
    cuts = ["confirm", "commit"] if not reject else []
    original = Loop.command

    def simulate(self, stage, script, *args):
        commands.append((stage, args))
        if stage == "match" and self.r["name"] == "sf-control" and not reject:
            write(root/"pass", "yes")
        if stage == "commit":
            assert len(read(self.state)["records"]) == 3
        original(self, stage, script, *args)
        if cuts and cuts[0] == stage:
            cuts.pop(0)
            raise Cut

    with patch.object(trial,"BASE",sha(root/"best")[:8]), patch.object(Loop,"idle",return_value=True), \
            patch.object(Loop,"command",simulate):
        while True:
            try:
                t.launch()
                break
            except Cut:
                t = trial.Trial(t.args)
        trial.Trial(t.args).launch()
    s = read(t.state)
    # Ranking uses the complete evidence even if the first match looked better.
    assert trial.rank(dict(lastResults=dict(match=dict(elo=15, llr=2),
                      combined=dict(elo=4, llr=1.2)))) == (4, 1.2)
    assert not cuts and s["stage"] == "done" and len(s["records"]) == 3
    assert s["poolRows"] == 600 and 0 < s["actualShare"] < .03 and s["passesPerRow"] <= 8
    assert (t.data/"coach4-loop/loop-state.json").read_text() == "paused cycle 20"
    assert all(k in ("train","match","confirm","history","commit") for k,_ in commands)
    train = [args for k,args in commands if k == "train"]
    assert len(train) == 3
    for i, args in enumerate(train):
        assert ("-ScoreOnly" in args) == (i == 1) and ("-Lc0" in args) == (i < 2)
        assert ("-BuildTrainer" in args) == (i == 0)
        for key,value in (("-Seed",20261223),("-FromCheckpoint",s["init"]),("-Superbatches",8),
                          ("-Lr","0.00001"),("-Share","0.000005")):
            assert args[args.index(key)+1] == value
    for k,args in commands:
        if k in ("match","confirm","commit"):
            assert args[args.index("-Old")+1] == str(root/"best")
            assert ("-AutoPromote" in args) == (k == "commit")
    assert len({args[args.index("-FromMatch")+1] for k,args in commands if k=="history"}) == (3 if reject else 5)
    if reject:
        assert "winner" not in s and not any(k=="commit" for k,_ in commands)
    else:
        assert s["promoted"] and s["winner"] == "lc0"
        assert len({args[args.index("-New")+1] for k,args in commands if k=="commit"}) == 1
        assert all(x["decision"] == "promote" for x in s["records"])


for reject in (False,True):
    with tempfile.TemporaryDirectory(prefix="trial space ") as tmp:
        scenario(Path(tmp),reject)
