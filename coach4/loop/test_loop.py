"""Hosted Windows only. The disposable repo contains no engine or training binaries."""
import csv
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
STAGES = "selfplay check label train match confirm commit history measure".split()


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(text) if isinstance(text, dict) else text)


def pool_fixture(root, folder, dataset, version=2):
    table = root / f"coach4/datagen/maps/leela-raw-cp-v{version}.tsv"
    lines = [line for line in table.read_text().splitlines() if not line.startswith("#")]
    knots = [dict(input_cp=float(r["raw_cp"]), leela_cp=float(r["label"]))
             for r in csv.DictReader(lines, delimiter="\t")]
    write(folder/"metadata.json",dict(schema=3,dataset_id=dataset,uniform_weight=True,
          score_units="raw-sf-calibrated-to-leela-cap-v1",relabelled_training_only=True,
          label_transform=dict(mode="monotone",cap=2500,knots=knots),
          row_filter=dict(max_abs_raw=400,mates_excluded=True)))
    write(folder/"positions-00.txt",(dataset+"\n")*99)
    write(folder/"stats.json",dict(positions=99,weighted_rows=99))
    write(folder/"COMPLETE","ok")


def stub():
    root = Path.cwd()
    args = sys.argv[2:]
    get = lambda key: Path(args[args.index(key)+1])
    name = sys.argv[1]
    stage = {"run_datagen":"selfplay", "check_datagen_run":"check", "relabel_finetune_all":"label",
             "night_train":"train", "night_finetune":"train", "elo_history":"history",
             "run_net_vs_net":"measure" if "-Measure" in args else "commit" if "-DecisionFile" in args else "confirm" if "-NoSprt" in args else "match"}[name]
    with (root / "calls").open("a") as f:
        print(stage, *args, file=f)
    if (root / "fail").exists():
        sys.exit(2)
    data = root / "data"
    loop = data / ("coach4-lc0-train" if (root/"trial").exists() else "coach4-loop")

    def pause():
        if (root / "kill").exists() and (root / "kill").read_text() == stage:
            write(root / "ready", stage)
            time.sleep(180)
            raise AssertionError("orphan stub")

    if stage == "selfplay":
        assert str(get("-SfNodes")) == "50000"
        selected = Path(get("-BestNet").read_text().splitlines()[0])
        run = get("-OutputRun")
        write(run / "book.snapshot.uci", "opening")
        write(run / "metadata.json", dict(book_sha256=sha(run/"book.snapshot.uci"),policy={"sf_nodes":50000}, net_sha256=sha(selected),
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
        pool_fixture(root, pool, pool.name, 1 if (root/"legacy").exists() else 2)
    elif stage == "train":
        assert "-TrainOnly" in args
        scratch = name == "night_train"
        out = get("-Out") if scratch else data / "finetune-tests"
        tag = str(get("-Id" if scratch else "-RunId"))
        for n in range(int(str(get("-StartBatch"))) if "-StartBatch" in args else 1, int(str(get("-Superbatches"))) + 1):
            cp = out / f"{tag}-{n}"
            assert not cp.exists()
            for f in ("raw.bin","optimiser_state/weights.bin","optimiser_state/momentum.bin","optimiser_state/velocity.bin","quantised.bin"):
                write(cp/f, "candidate"+tag+str(n))
            write(cp/"shape.json",dict(quantised_sha256=sha(cp/"quantised.bin")))
            write(cp/"complete.json",{str(f.relative_to(cp)):sha(f) for f in cp.rglob("*") if f.is_file()})
            if n == 1:
                pause()
    elif stage == "commit":
        assert "-AutoPromote" in args
        assert json.loads(get("-DecisionFile").read_text())["decision"]=="promote"
        pause()
        write(get("-SharedPack")/"BEST_NET.txt", str(get("-New")))
        stage="after-commit"
        pause()
    elif stage in ("confirm","match","measure"):
        assert "-AutoPromote" not in args
        if stage=="confirm":
            assert "-SkipBuild" in args and "-ScreenOnly" in args
            assert json.loads((loop/("trial-status.json" if (root/"trial").exists() else "loop-status.json")).read_text())["matchNumber"]==2
        folder = root/"coach4/pack/matches"/(str(get("-LoopTag"))+"_8p01")
        if (folder/"config.json").exists():
            assert json.loads((folder/"config.json").read_text())["rounds"] == 2000
            write(root/"resumed","ok")
            if (folder/"SUMMARY.txt").exists():
                return
        engines=[]
        for side, key in (("new","-New"), ("best","-Old")):
            net=sha(get(key))
            opts={"EvalFile":str(get("-SharedPack")/"nets"/("net-"+net[:12]+".bin")),
                  "Hash":"16","OpeningVariety":"false"}
            engines.append(dict(name=side+"-"+net[:8],cmd=str(root/"coach4/pack/coach4-nnue.exe"),
                                limit=dict(tc=dict(time=8000,increment=100)), options=list(opts.items())))
        sprt=dict(enabled=stage=="match",elo0=0,elo1=10,alpha=.05,beta=.05,model="normalized")
        bins=[114,481,348,391,517,149]
        verdict="UNDECIDED: cap (LLR 2.61 of 2.94)" if stage=="match" else "PASS: above 50%"
        if stage=="match":
            if (root/"pass").exists():
                verdict="PASS: SPRT accepted H1"
            if (root/"reject").exists():
                verdict="REJECT: SPRT accepted H0"
            if (root/"below").exists():
                bins=[155,461,363,421,436,164]
        elif stage=="confirm" and (root/"decline").exists():
            bins=[143,480,330,433,487,127]
            verdict="NEAR MISS: below 50%"
        stats={" vs ".join(e["name"] for e in engines):dict(zip(
            ("penta_LL","penta_LD","penta_WL","penta_DD","penta_WD","penta_WW"),bins))}
        write(folder/"settings.txt", ("exe sha256 "+sha(root/"coach4/pack/coach4-nnue.exe")+"\n")*2)
        write(folder/"config.json",dict(rounds=2000, games=2, engines=engines, stats=stats,sprt=sprt,
              concurrency=int(str(get("-Concurrency"))), opening=dict(file=str(get("-Book"))),
              seed=int(str(get("-Srand"))) if "-Srand" in args else 16924663218500583409))
        pause()
        write(folder/"SUMMARY.txt",f"Coach pack: test\nGames: 4000, new score 55%\nElo: 30 +/- 5\n{verdict}\n")
        if stage=="match" and (root/"before-confirm").exists():
            write(loop/"STOP_LOOP","pause")
        stage="after-"+stage
        pause()
    elif stage == "history":
        path = get("-HistoryDir")/"ELO-HISTORY.csv"
        path.parent.mkdir(exist_ok=True)
        with path.open("w", newline="") as f:
            csv.writer(f).writerows([["Id","Note"],[get("-FromMatch").name,args[args.index("-Note")+1]]])
        pause()
    else:
        pause()


class Fixture:
    def __init__(self, root, **kwargs):
        self.root = root
        self.loop = root/"data/coach4-loop"
        self.script = root/"loop/run_loop.ps1"
        self.script.parent.mkdir()
        shutil.copy(HERE/"pentanomial.py",self.script.parent)
        write(root/"shared/coach4/pack/8moves_v3.pgn","book")
        write(root/"coach4/pack/coach4-nnue.exe","stub")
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
        shutil.copy(HERE/"pools.ps1",self.script.parent)
        shutil.copy(HERE.parent/"pack/finetune_helpers.ps1",root/"coach4/pack")
        shutil.copytree(HERE.parent/"datagen/maps",root/"coach4/datagen/maps")
        self.pools = root/"data/selfplay-relabel"
        for name in ["older-a","older-b","old-v1","unfinished"]:
            pool_fixture(root,self.pools/name,name,1 if name=="old-v1" else 2)
        write(self.pools/"unfinished/INCOMPLETE","yes")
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
            from controller import capped_mix
            assert capped_mix(1000000,.03,8,8)[0] == .009999
            assert capped_mix(3590000,.03,8,8)[0] == .03
            config=self.script.parent/"loop-config.json"
            cfg=json.loads(config.read_text())
            defaults=json.loads((HERE/"loop-config.json").read_text())
            cfg.update(positionsPerCycle=defaults["positionsPerCycle"],minFreeGB=20)
            for recipe in defaults["recipes"]:
                cfg["recipes"]=[recipe]
                write(config,cfg)
                before=snapshot()
                output=self.launch(dry=True)
                assert before==snapshot()
                for line in output.splitlines():
                    print("DRY_LOG", recipe["name"], line)
                assert all(stage+" " in output for stage in STAGES[3:])
                assert ("run_datagen.ps1" in output)==recipe.get("selfplay",True)
                assert ("-ScoreOnly" in output)==recipe.get("scoreOnly",False)
            return
        if case in ("duplicate","legacy","mutated"):
            if case=="duplicate":
                pool_fixture(self.root,self.pools/"duplicate","older-a")
                expected="Duplicate underlying"
            elif case=="legacy":
                write(self.root/"legacy","yes")
                expected="failed COMPLETE V2"
            else:
                self.kill("train")
                write(self.pools/"older-a/positions-00.txt","changed\n"*99)
                expected="Frozen training pools changed"
            output=self.launch(fail=True)
            assert expected in output, output
            assert (self.root/"calls").read_text().count("train ") == int(case=="mutated")
            return
        if case in ("pass","reject","below","decline"):
            write(self.root/case,"yes")
            self.launch()
            calls = (self.root/"calls").read_text()
            assert ("-Measure" in calls)==("-AutoPromote" in calls)==(case=="pass")
            assert calls.count("-NoSprt")==int(case=="decline")
            if case=="pass":
                return
            if case=="decline":
                assert calls.count("Combined Elo")==2 and calls.count("decline")==2
            assert (self.root/"shared/coach4/pack/BEST_NET.txt").read_text()==str(self.root/"best")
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
        elif case=="before-confirm":
            write(self.root/case,"yes")
            self.launch()
            saved=json.loads((self.loop/"loop-state.json").read_text())
            assert saved["matchNumber"]==2 and "decision" not in saved
            assert "-NoSprt" not in (self.root/"calls").read_text()
            (self.loop/"STOP_LOOP").unlink()
        elif case in ("after-commit","after-confirm","old-finished"):
            self.kill("after-match" if case=="old-finished" else case)
            if case=="old-finished":
                from controller import Loop
                for file in self.loop.glob("loop-state*.json"):
                    state=json.loads(file.read_text())
                    for key in ("checksum","seeds","bookSha","matchNumber"):
                        state.pop(key,None)
                    write(file,dict(state,checksum=Loop.checksum(state)))
                file=next(self.root.rglob("*_vs_match_8p01/config.json"))
                cfg=json.loads(file.read_text())
                cfg["seed"]=16924663218500583409
                write(file,cfg)
        elif case in STAGES:
            self.kill(case)
            if case=="train":
                frozen=json.loads((self.loop/"loop-state.json").read_text())["pools"]
                pool_fixture(self.root,self.pools/"new-night","new-night")
        elif case=="damage":
            self.kill("match")
            write(self.loop/"loop-state.json","")
            write(next(self.root.rglob("*_vs_match_8p01/config.json")),"{broken")
        elif case=="damaged-candidate":
            self.kill("match")
            write(next(self.root.rglob("*-2/quantised.bin")), "")
        elif case=="wrong-clock":
            self.kill("match")
            path=next(self.root.rglob("*_vs_match_8p01/config.json"))
            cfg=json.loads(path.read_text())
            cfg["engines"][1]["limit"]["tc"]["time"]=60000
            write(path,cfg)
        elif case=="damaged-checkpoint":
            self.kill("train")
            write(next(self.root.rglob("raw.bin")),"")
        output=self.launch()
        assert "RELEASE DUE" in output
        assert json.loads((self.loop/"loop-status.json").read_text())["stage"]=="done"
        calls=(self.root/"calls").read_text().splitlines()
        assert list(dict.fromkeys(x.split()[0] for x in calls)) == STAGES
        if case=="train":
            state=json.loads((self.loop/"loop-state.json").read_text())
            assert state["pools"]==frozen and "new-night" not in " ".join(calls)
            assert "-StartBatch 2" in "\n".join(calls)
        if case=="selfplay":
            assert "-Resume " in "\n".join(calls)
        if case in ("confirm","match","measure"):
            assert (self.root/"resumed").exists()
        if case in ("before-confirm","confirm","commit","after-commit"):
            assert sum(line.startswith("match ") for line in calls)==1
        if case=="wrong-clock":
            assert not (self.root/"resumed").exists() and list(self.root.rglob("*.aside-*"))
        if case=="damage":
            assert len(list(self.root.rglob("*.aside-*")))>=2
        if case in ("damaged-checkpoint", "damaged-candidate"):
            assert list(self.root.rglob("*.aside-*"))
        if case=="full":
            state=json.loads((self.loop/"loop-state.json").read_text())
            status=json.loads((self.loop/"loop-status.json").read_text())
            assert state["seeds"]["match"] != state["seeds"]["confirm"]
            assert status["lastResults"]["combined"]["decision"]=="promote"
            assert sum("Combined Elo" in line for line in calls)==2
            assert state["lastResults"]["measure"]["releaseSha256"] == status["releaseSha256"] == sha(self.root/"best")
            assert status["lastResults"]["measure"]["releaseSha256"] == status["releaseSha256"]
            assert len(state["pools"])==3
            assert all(sha(Path(p["path"]))==p["sha256"] for p in state["pools"])
            assert state["poolRows"]==status["poolRows"]==297
            assert state["actualShare"]==status["actualShare"]==.000011
            assert 7 < state["passesPerRow"]==status["passesPerRow"] <= 8
            assert "-Pool "+"+".join(p["path"] for p in state["pools"]) in " ".join(calls)
            assert "Self-play share 0.000011" in " ".join(calls)
            assert "old-v1" not in " ".join(calls)
            for name in ("ft3-score","control","scratch6"):
                start=len((self.root/"calls").read_text().splitlines())
                result=self.launch()
                status=json.loads((self.loop/"loop-status.json").read_text())
                assert status["recipe"]["name"]==name
                if name=="ft3-score":
                    assert status["poolRows"]==396
                else:
                    assert "skipping selfplay, check and label" in result
                    assert status["skippedStages"]==STAGES[:3]
                    assert status["actualShare"]==status["poolRows"]==status["passesPerRow"]==0
                    cmds=(self.root/"calls").read_text().splitlines()[start:]
                    assert list(dict.fromkeys(line.split()[0] for line in cmds))==STAGES[3:]
                    assert "-Pool" not in cmds[0]
            calls=(self.root/"calls").read_text()
            assert calls.count("-ScoreOnly")==1 and "scratch6" in calls and "-Share 0 " in calls


if __name__=="__main__":
    if Path(__file__).name=="stub.py":
        stub()
    else:
        cases = {"early":["dry","duplicate","legacy","mutated","low","damaged-candidate","wrong-clock","stop","fail","selfplay","check","label"],
                 "rules":["pass","reject","below","decline","old-finished","before-confirm","after-confirm","after-commit","commit"],
                 "late":["train","confirm","match","history","measure","damage","damaged-checkpoint","full"]}
        for case in cases[sys.argv[2]]:
            with tempfile.TemporaryDirectory(prefix="loop space ") as tmp:
                Fixture(Path(tmp),minFreeGB=10**9 if case=="low" else 0).scenario(case)
