"""Hosted Windows only. The disposable repo contains no engine or training binaries."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).parent
SHELL = sys.argv[1]
STAGES = "selfplay check label train match history measure".split()


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(text) if isinstance(text, dict) else text)


def stub():
    root = Path.cwd()
    args = sys.argv[2:]
    get = lambda key: Path(args[args.index(key)+1])
    name = sys.argv[1]
    stage = {"run_datagen":"selfplay", "check_datagen_run":"check", "relabel_finetune_all":"label",
             "night_train":"train", "night_finetune":"train", "elo_history":"history",
             "run_net_vs_net":"measure" if "-Measure" in args else "match"}[name]
    with (root / "calls").open("a") as f:
        print(stage, *args, file=f)
    if (root / "fail").exists():
        sys.exit(2)
    data = root / "data"
    loop = data / "coach4-loop"

    def pause():
        if (root / "kill").exists() and (root / "kill").read_text() == stage:
            write(root / "ready", stage)
            time.sleep(180)
            raise AssertionError("orphan stub")

    if stage == "selfplay":
        assert str(get("-SfNodes")) == "50000"
        selected = Path(get("-BestNet").read_text().splitlines()[0])
        run = get("-OutputRun")
        write(run / "metadata.json", dict(policy={"sf_nodes":50000}, net_sha256=sha(selected),
              stockfish_name="Stockfish 19"))
        shutil.copy(selected, run / "net.snapshot.bin")
        for key in ("positions-00.txt","scores-00.tsv","games-00.tsv","zobrist.bin"):
            write(run / key, "rows")
        write(run / "checkpoint.json", dict(counts={"positions":100}, lengths=[4]*4))
        pause()
        write(run / "stats.json", dict(positions=100))
        write(run / "COMPLETE","ok")
        if (root/"stop").exists():
            write(loop/"STOP_LOOP","")
    elif stage == "label":
        pool = data/"selfplay-relabel"/(str(get("-OnlyRun"))+"-leela-v2-raw400")
        write(pool/"metadata.json",dict(schema=3))
        pause()
        write(pool/"positions-00.txt","data")
        write(pool/"stats.json",dict(positions=99))
        write(pool/"COMPLETE","ok")
    elif stage == "train":
        assert "-TrainOnly" in args
        scratch = name == "night_train"
        out = get("-Out") if scratch else data / "finetune-tests"
        tag = str(get("-Id" if scratch else "-RunId"))
        for n in range(int(str(get("-StartBatch"))) if "-StartBatch" in args else 1, 3):
            cp = out / f"{tag}-{n}"
            assert not cp.exists()
            for f in ("raw.bin","optimiser_state/weights.bin","quantised.bin"):
                write(cp/f, "candidate"+tag+str(n))
            write(cp/"shape.json",dict(quantised_sha256=sha(cp/"quantised.bin")))
            write(cp/"complete.json",{str(f.relative_to(cp)):sha(f) for f in cp.rglob("*") if f.is_file()})
            if n == 1:
                pause()
    elif stage in ("match","measure"):
        assert ("-Measure" in args) != ("-AutoPromote" in args)
        folder = root/"coach4/pack/matches"/(str(get("-LoopTag"))+"_8p01")
        if (folder/"config.json").exists():
            assert json.loads((folder/"config.json").read_text())["rounds"] == 2000
            write(root/"resumed","ok")
        write(folder/"config.json",dict(rounds=2000, games=2, engines=[1,2], stats={}))
        pause()
        verdict = "PASS: SPRT accepted H1" if stage == "match" else "PASS: measured"
        write(folder/"SUMMARY.txt",f"Coach pack: test\nGames: 4000, new score 55%\nElo: 30 +/- 5\n{verdict}\n")
        if stage=="match":
            write(get("-SharedPack")/"BEST_NET.txt", str(get("-New")))
    elif stage == "history":
        write(get("-HistoryDir")/"ELO-HISTORY.csv", "Id\n"+get("-FromMatch").name+"\n")
        pause()
    else:
        pause()


class Fixture:
    def __init__(self, root, **kwargs):
        self.root = root
        self.loop = root/"data/coach4-loop"
        self.script = root/"loop/run_loop.ps1"
        self.script.parent.mkdir()
        shutil.copy(HERE/"run_loop.ps1", self.script)
        write(self.script.parent/"controller.py", (HERE/"controller.py").read_text().replace(
              "IDLE_SECONDS = 180", "IDLE_SECONDS = 0").replace("POLL = 5", "POLL = .1"))
        write(self.script.parent/"busy.ps1","exit 0")
        shutil.copy(__file__,root/"stub.py")
        for name in ("run_datagen","check_datagen_run","relabel_finetune_all","night_train",
                     "night_finetune","run_net_vs_net","elo_history"):
            write(root/"coach4/pack"/(name+".ps1"), f"& python -B stub.py {name} @args\nexit $LASTEXITCODE\n")
        write(root/"best","best")
        write(root/"shared/coach4/pack/BEST_NET.txt",str(root/"best"))
        (root/"data").mkdir()
        cfg=json.loads((HERE/"loop-config.json").read_text())
        cfg.update(worktree=str(root),bestWorktree=str(root/"shared"),dataRoot=str(root/"data"),
                   positionsPerCycle=100,releaseNet=str(root/"best"),releaseSha256=sha(root/"best"),minFreeGB=0)
        cfg.update(kwargs)
        for r in cfg["recipes"]:
            r.update(superbatches=2,saveRate=1)
        write(self.script.parent/"loop-config.json",cfg)

    def launch(self, dry=False, background=False, fail=False):
        cmd=[SHELL,"-NoProfile","-ExecutionPolicy","Bypass","-File",str(self.script),"-Once"]
        if not dry:
            cmd.append("-SirApproved")
        if background:
            return subprocess.Popen(cmd,cwd=self.root)
        p=subprocess.run(cmd,cwd=self.root,capture_output=True,text=True,timeout=100)
        print(p.stdout[-450:],p.stderr[-900:])
        assert bool(p.returncode)==fail,(p.stdout,p.stderr)
        return p.stdout+p.stderr

    def kill(self,stage):
        write(self.root/"kill",stage)
        p=self.launch(background=True)
        try:
            for _ in range(600):
                assert p.poll() is None, "launcher exited early"
                if (self.root/"ready").exists():
                    break
                time.sleep(.1)
            else:
                raise AssertionError(stage)
            if stage=="selfplay":
                assert "lock" in self.launch(fail=True)
        finally:
            p.kill()
            p.wait()
        time.sleep(1)
        (self.root/"kill").unlink()

    def scenario(self,case):
        print("TEST",case,flush=True)
        if case=="dry":
            snapshot=lambda:{p:(p.stat().st_mtime_ns,sha(p) if p.is_file() else "") for p in self.root.rglob("*")}
            before=snapshot()
            output=self.launch(dry=True)
            assert before==snapshot() and all(x in output for x in STAGES)
            return
        if case=="low":
            assert "Low free space" in self.launch() and not (self.root/"calls").exists()
            return
        if case=="fail":
            write(self.root/"fail","")
            assert "two failures" in self.launch(fail=True)
            assert len((self.root/"calls").read_text().splitlines())==2
            return
        if case=="stop":
            write(self.root/"stop","")
            self.launch()
            assert len((self.root/"calls").read_text().splitlines())==1
            (self.loop/"STOP_LOOP").unlink()
        elif case in STAGES:
            self.kill(case)
        elif case=="damage":
            self.kill("match")
            write(self.loop/"loop-state.json","")
            write(next(self.root.rglob("config.json")),"{broken")
        elif case=="damaged-checkpoint":
            self.kill("train")
            write(next(self.root.rglob("raw.bin")),"")
        output=self.launch()
        assert "RELEASE DUE" in output
        assert json.loads((self.loop/"loop-status.json").read_text())["stage"]=="done"
        calls=(self.root/"calls").read_text().splitlines()
        assert list(dict.fromkeys(x.split()[0] for x in calls)) == STAGES
        if case=="train":
            assert "-StartBatch 2" in "\n".join(calls)
        if case=="selfplay":
            assert "-Resume " in "\n".join(calls)
        if case in ("match","measure"):
            assert (self.root/"resumed").exists()
        if case=="damage":
            assert len(list(self.root.rglob("*.aside-*")))>=2
        if case=="damaged-checkpoint":
            assert list(self.root.rglob("*.aside-*"))
        if case=="full":
            for _ in range(3):
                self.launch()
            calls=(self.root/"calls").read_text()
            assert calls.count("-ScoreOnly")==1 and "scratch6" in calls and "-Share 0 " in calls


if __name__=="__main__":
    if Path(__file__).name=="stub.py":
        stub()
    else:
        cases = {"early":["dry","low","stop","fail","selfplay","check","label"],
                 "late":["train","match","history","measure","damage","damaged-checkpoint","full"]}
        for case in cases[sys.argv[2]]:
            with tempfile.TemporaryDirectory(prefix="loop space ") as tmp:
                Fixture(Path(tmp),minFreeGB=10**9 if case=="low" else 0).scenario(case)
