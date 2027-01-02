"""Windows supervisor. Engine, data, training and promotion policy live in the pack."""
import pentanomial
import argparse
import base64
import csv
import ctypes
from fractions import Fraction
import hashlib
import json
import msvcrt
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import threading
import time
import uuid

STAGES = ("selfplay", "check", "label", "train", "match", "history", "measure", "done")
IDLE_SECONDS = 180
POLL = 5


def capped_mix(rows, requested, superbatches, limit):
    # MixedReader uses integer parts per million. Never round the ceiling up.
    total = superbatches * 6104 * 16384
    ppm = min(int(Fraction(str(requested)) * 10**6),
              Fraction(str(limit)) * rows * 10**6 // total)
    if ppm < 1:
        raise ValueError("Too few pool rows for even one part per million within maxPassesPerRow")
    return ppm / 10**6, total * ppm / (rows * 10**6)


def supervise(parent):
    # A private kill-on-close job contains *only* this invocation and its children.
    # Killing the PowerShell launcher or the supervisor must not orphan a trainer.
    k = ctypes.WinDLL("kernel32", use_last_error=True)
    k.CreateJobObjectW.restype = k.OpenProcess.restype = ctypes.c_void_p
    job = ctypes.c_void_p(k.CreateJobObjectW(None, None))
    limits = ctypes.create_string_buffer(144 if ctypes.sizeof(job) == 8 else 112)
    ctypes.c_uint32.from_buffer(limits, 16).value = 0x2000
    if not (job.value and k.SetInformationJobObject(job, 9, limits, len(limits))
            and k.AssignProcessToJobObject(job, ctypes.c_void_p(-1))):
        raise ctypes.WinError(ctypes.get_last_error())
    owner = ctypes.c_void_p(k.OpenProcess(0x100000, False, parent))
    if not owner.value:
        raise ctypes.WinError(ctypes.get_last_error())

    def watch():
        k.WaitForSingleObject(owner, -1)
        os._exit(2)

    threading.Thread(target=watch, daemon=True).start()


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def read(path):
    text = path.read_text(encoding="utf-8-sig")
    value = json.loads(text)
    if not isinstance(value, dict) or not value:
        raise ValueError(f"Invalid object in {path}")
    return value


def atomic(path, value):
    tmp = path.with_name(path.name + ".tmp")
    with tmp.open("w", encoding="utf-8") as f:
        json.dump(value, f, indent=2, allow_nan=False)
        f.flush()
        os.fsync(f.fileno())
    for attempt in range(10):
        try:
            os.replace(tmp, path)
            return
        except PermissionError:
            if attempt == 9:
                raise
            time.sleep(.1)


def preserve(path):
    if path.exists():
        target = path.with_name(path.name + ".aside-" + uuid.uuid4().hex[:10])
        path.rename(target)
        print("Moved aside", path, "to", target)


def lock(path):
    handle = path.open("a+b")
    try:
        handle.seek(0)
        msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
        return handle
    except OSError:
        handle.close()
        raise


def verify_checkpoint(folder):
    seal = read(folder / "complete.json")
    required = {"shape.json", "raw.bin", "quantised.bin", "optimiser_state/weights.bin",
                "optimiser_state/momentum.bin", "optimiser_state/velocity.bin"}
    files = {f.relative_to(folder).as_posix(): f for f in folder.rglob("*")
             if f.is_file() and f.name != "complete.json"}
    expected = {Path(k).as_posix(): v for k, v in seal.items()}
    if not required <= files.keys() or files.keys() != expected.keys():
        raise ValueError(f"Incomplete checkpoint {folder}")
    for key, path in files.items():
        if not path.stat().st_size or digest(path) != expected[key]:
            raise ValueError(f"Checkpoint hash mismatch {path}")
    shape = read(folder / "shape.json")
    if shape["quantised_sha256"] != expected["quantised.bin"]:
        raise ValueError(f"Shape mismatch {folder}")


def summary(folder, measure):
    lines = (folder / "SUMMARY.txt").read_text(errors="replace").splitlines()
    if len(lines) < 4 or not lines[0].startswith("Coach pack: "):
        raise ValueError("Damaged SUMMARY.txt")
    count = re.match(r"Games: (\d+),", lines[1])
    elo = re.search(r"Elo:\s*([+-]?[\d.]+)\s*\+/-", lines[2])
    if not count or int(count[1]) < 1:
        raise ValueError("Missing game count")
    if lines[3].startswith("Not finished"):
        return None
    if measure and (int(count[1]) < 4000 or not elo):
        raise ValueError("Incomplete measurement")
    if not measure and not re.match(r"PASS: SPRT accepted H1|REJECT: SPRT accepted H0|UNDECIDED:", lines[3]):
        raise ValueError("Unrecognized SPRT result")
    return dict(games=int(count[1]), elo=float(elo[1]) if elo else None,
                verdict=lines[3], folder=str(folder))


class Loop:
    def __init__(self, args):
        self.args = args
        self.cfg = c = read(args.config)
        self.data = Path(c["dataRoot"]).resolve()
        self.repo = Path(c["worktree"]).resolve()
        self.pack = self.repo / "coach4/pack"
        self.shared = Path(c["bestWorktree"]).resolve() / "coach4/pack"
        self.best = self.shared / "BEST_NET.txt"
        self.release = self.shared / c["releaseNet"]
        self.history = self.shared / "history"
        self.root = self.data / "coach4-loop"
        self.state = self.root / "loop-state.json"
        self.backup = self.root / "loop-state.backup.json"
        self.status = self.root / "loop-status.json"
        self.stop = self.root / "STOP_LOOP"
        self.dry = not args.approved
        self.s = {}
        self.progress = {}
        self.signature = digest(args.config)
        if c["positionsPerCycle"] <= 0 or c["minFreeGB"] < 0 or not c["recipes"]:
            raise ValueError("Invalid capacity or recipe settings")
        if Fraction(str(c.get("maxPassesPerRow", 8))) <= 0:
            raise ValueError("maxPassesPerRow must be positive")
        for r in c["recipes"]:
            mixed = r.get("share", 0) > 0
            if r.get("selfplay", mixed) is not mixed or (mixed and r["type"] != "finetune"):
                raise ValueError(f"Inconsistent selfplay settings {r}")
            if (r["type"] not in ("scratch", "finetune") or r["superbatches"] < 1
                    or r["saveRate"] < 1 or not re.fullmatch("[a-zA-Z0-9_-]+", r["name"])
                    or not 0 <= r.get("share", 0) < 1):
                raise ValueError(f"Invalid recipe {r}")

    def best_net(self):
        lines = self.best.read_text(encoding="utf-8-sig").splitlines()
        path = self.shared / lines[0].strip().strip('"')
        sha = digest(path)
        if not path.stat().st_size or any(line.lower().startswith("sha-256:") and
                line.split(":", 1)[1].strip().lower() != sha for line in lines):
            raise ValueError(f"Invalid BEST_NET selection {path}")
        return path, sha

    def load(self):
        records = []
        found = False
        for p in (self.state, self.backup):
            if not p.exists():
                continue
            found = True
            try:
                doc = read(p)
                checksum = doc.pop("checksum")
                if (checksum != self.checksum(doc) or doc["stage"] not in STAGES
                        or not isinstance(doc["cycle"], int) or doc["cycle"] < 1):
                    raise ValueError("Invalid state")
                records.append(doc)
            except (ValueError, KeyError, TypeError):
                if not self.dry:
                    preserve(p)
                else:
                    print("Would quarantine", p)
        if not records and (found or any(self.root.glob("loop-state*.aside-*"))):
            raise ValueError("No intact loop journal. Restore the saved state before continuing.")
        if records:
            self.s = max(records, key=lambda s: s["sequence"])
            if self.s["stage"] != "done" and self.s["config"] != self.signature:
                raise ValueError("Restore the cycle's original loop-config.json to resume")
            self.paths()

    @staticmethod
    def checksum(doc):
        return hashlib.sha256(json.dumps(doc, sort_keys=True).encode()).hexdigest()

    def save(self):
        self.s["sequence"] += 1
        record = dict(self.s, checksum=self.checksum(self.s))
        atomic(self.backup, record)
        atomic(self.state, record)

    def new_cycle(self, number):
        recipe = self.cfg["recipes"][(number - 1) % len(self.cfg["recipes"])]
        net, sha = self.best_net()
        if digest(self.release) != self.cfg["releaseSha256"]:
            raise ValueError("Last release SHA mismatch")
        mixed = recipe.get("share", 0) > 0
        self.s = dict(cycle=number, stage="selfplay" if mixed else "train",
                      skippedStages=[] if mixed else list(STAGES[:3]),
                      poolRows=0, passesPerRow=0, actualShare=None if mixed else 0, recipe=recipe, config=self.signature,
                      sequence=self.s.get("sequence", 0), best=str(net), bestSha=sha,
                      errors=[], failures=0, lastResults=self.s.get("lastResults", {}),
                      promoted=False, checkpoint=0)
        self.paths()
        if not self.dry:
            if ((mixed and (self.run.exists() or self.pool.exists())) or self.candidate.exists()
                    or any(self.out.glob(self.tag + "-*"))
                    or any(self.folder(k).exists() for k in ("confirm","match","measure"))):
                raise ValueError("Existing cycle files without a matching journal. Restore the journal.")
            self.save()

    def paths(self):
        self.r = self.s["recipe"]
        self.tag = f"loop-{self.s['cycle']:06}-{self.r['name']}"
        self.run = self.data / "selfplay" / ("run-" + self.tag)
        self.pool = self.data / "selfplay-relabel" / (self.run.name + "-leela-v2-raw400")
        self.use_lc0 = self.r.get("labels") == "lc0"
        self.training_pool = self.data/"selfplay-lc0"/self.pool.name if self.use_lc0 else self.pool
        self.out = self.data / ("finetune-tests" if self.r["type"] == "finetune" else "checkpoints-night")
        self.candidate = self.checkpoint(self.r["superbatches"]) / "quantised.bin"
        self.mapping = {"selfplay": self.run / "checkpoint.json",
                        "train": self.out / (self.tag + ".progress.json"),
                        "label": self.pool / "stats.json"}
        for stage in ("confirm", "match", "measure"):
            self.mapping[stage] = self.folder(stage) / "config.json"

    def checkpoint(self, n):
        return self.out / f"{self.tag}-{n}"

    def folder(self, stage):
        return self.pack / "matches" / f"net_{self.tag}_vs_{stage}_8p01"

    def free(self):
        return min(shutil.disk_usage(p).free for p in (self.data, self.repo, self.shared)) / 2**30

    def report(self, phase):
        atomic(self.status, dict(cycle=self.s.get("cycle", 1), stage=self.s.get("stage", "idle"),
               phase=phase, updatedUtc=time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
               matchNumber=self.s.get("matchNumber") if self.s.get("stage") == "match" else None,
               progress=self.progress, bestNet=self.s.get("currentBest", self.s.get("best")),
               releaseSha256=self.cfg["releaseSha256"],
               lastResults=self.s.get("lastResults", {}), freeGB=round(self.free(), 2),
               skippedStages=self.s.get("skippedStages", []),
               poolRows=self.s.get("poolRows", 0), passesPerRow=self.s.get("passesPerRow", 0),
               actualShare=self.s.get("actualShare"),
               errors=self.s.get("errors", []), recipe=self.s.get("recipe")))

    def stopping(self):
        if self.stop.exists() or self.free() < self.cfg["minFreeGB"]:
            why = "STOP_LOOP" if self.stop.exists() else "Low free space"
            print(why, "stopped before next stage")
            self.report(why)
            return True
        return False

    def busy(self):
        probe = subprocess.run([self.args.shell, "-NoProfile", "-ExecutionPolicy", "Bypass",
                                "-File", str(Path(__file__).with_name("busy.ps1"))], timeout=25)
        if probe.returncode not in (0, 1):
            raise RuntimeError("Idle probe failed")
        return probe.returncode == 1

    def idle(self):
        print("Waiting for three idle minutes")
        since = None
        while not self.stopping():
            self.report("waiting")
            if self.busy():
                since = None
            elif since is None:
                since = time.monotonic()
            if since is not None and time.monotonic() - since >= IDLE_SECONDS:
                return True
            time.sleep(POLL)
        return False

    def recover_train(self):
        latest = 0
        for n in range(1, self.r["superbatches"] + 1):
            folder = self.checkpoint(n)
            preserve(Path(str(folder) + ".partial"))
            if not folder.exists():
                continue
            try:
                verify_checkpoint(folder)
                latest = n
            except (KeyError, ValueError, FileNotFoundError) as e:
                print(e)
                preserve(folder)
        for suffix in ("-training.json", "-mix.json", ".progress.json"):
            path = self.out / (self.tag + suffix)
            if path.exists():
                try:
                    doc = read(path)
                    if suffix == ".progress.json" and (doc.get("id") != self.tag or not doc.get("started_utc")):
                        raise ValueError("Damaged progress")
                    if not latest:
                        preserve(path)
                except ValueError:
                    preserve(path)
        if latest:
            for suffix in ("-mix.json", "-training.json"):
                copy = self.checkpoint(latest) / (self.tag + suffix)
                original = self.out / copy.name
                if copy.exists() and (not original.exists() or digest(original) != digest(copy)):
                    preserve(original)
                    shutil.copyfile(copy, original)
        self.s["checkpoint"] = latest
        self.save()
        return latest

    def recover_run(self):
        if not self.run.exists():
            return []
        try:
            meta = read(self.run / "metadata.json")
            cp = read(self.run / "checkpoint.json")
            if (meta["net_sha256"] != self.s["bestSha"] or meta["policy"]["sf_nodes"] != 50000
                    or not meta["stockfish_name"].startswith("Stockfish 19")
                    or digest(self.run / "book.snapshot.uci") != meta["book_sha256"]
                    or digest(self.run / "net.snapshot.bin") != self.s["bestSha"]):
                raise ValueError("Wrong net or teacher")
            for name, size in zip(("positions-00.txt", "scores-00.tsv", "games-00.tsv", "zobrist.bin"),
                                  cp["lengths"], strict=True):
                if (self.run / name).stat().st_size < size:
                    raise ValueError("Short dataset file")
            if self.complete(self.run) and cp["counts"]["positions"] >= self.cfg["positionsPerCycle"]:
                read(self.run / "stats.json")
                return None
            return ["-Resume", self.run]
        except (ValueError, KeyError, FileNotFoundError, TypeError) as e:
            print("Cannot resume self-play:", e)
            preserve(self.run)
            for suffix in (".pgn", ".pgn.pending.json", ".pgn.state.json"):
                preserve(self.run.with_suffix(suffix))
            return []

    @staticmethod
    def complete(folder):
        return (folder / "COMPLETE").is_file() and not (folder / "INCOMPLETE").exists()

    def recover_match(self, stage, finished=False):
        folder = self.folder(stage)
        saved = folder / "config.json"
        result = folder / "SUMMARY.txt"
        if not finished and result.exists():
            try:
                if summary(folder, stage != "match"):
                    return
            except ValueError:
                preserve(result)
        if saved.exists():
            try:
                cfg = read(saved)
                if (len(cfg["engines"]) != 2 or cfg["games"] != 2 or cfg["rounds"] != 2000
                        or not isinstance(cfg["stats"], (list, dict))):
                    raise ValueError("Invalid fastchess autosave")
                sprt = cfg["sprt"]
                if sprt["enabled"] != (stage == "match") or (stage == "match" and
                        [sprt[k] for k in ("elo0","elo1","alpha","beta","model")] != [0,10,.05,.05,"normalized"]):
                    raise ValueError("SPRT settings differ")
                old = self.s["bestSha"] if stage != "measure" else self.cfg["releaseSha256"]
                for engine, side, sha in zip(cfg["engines"], ("new","best"), (self.s["candidateSha"], old)):
                    options = dict(engine["options"])
                    tc = engine["limit"]["tc"]
                    if (engine["name"] != side + "-" + sha[:8] or
                            Path(engine["cmd"]) != self.pack / "coach4-nnue.exe" or engine.get("args") or
                            tc["time"] != 8000 or tc["increment"] != 100 or
                            str(options.get("Hash")) != "16" or options.get("OpeningVariety") != "false" or
                            Path(options["EvalFile"]) != self.shared / "nets" / ("net-" + sha[:12] + ".bin")):
                        raise ValueError("Saved engines, options or clock differ")
                if stage != "measure":
                    if (cfg["concurrency"] != self.cfg["threads"] or
                            Path(cfg["opening"]["file"]) != self.shared/"8moves_v3.pgn" or
                            cfg["seed"] != self.s["seeds"][stage]):
                        raise ValueError("Opening book, concurrency or seed changed")
                if finished:
                    return cfg
                print("Resuming from", saved)
            except (KeyError, ValueError, TypeError) as e:
                if finished:
                    raise
                print("Cannot resume match:", e)
                preserve(folder)

    def command(self, stage, script, *params):
        cmd = list(map(str, [self.args.shell, "-NoProfile", "-NonInteractive", "-ExecutionPolicy",
                            "Bypass", "-File", self.pack / (script + ".ps1"), *params]))
        print(stage, subprocess.list2cmdline(cmd))
        if self.dry:
            return
        target = self.mapping.get(stage)
        with subprocess.Popen(cmd, cwd=self.repo) as child:
            while True:
                try:
                    code = child.wait(timeout=30)
                    break
                except subprocess.TimeoutExpired:
                    if target and target.exists():
                        try:
                            obj = read(target)
                            self.progress = {k: obj[k] for k in ("counts", "superbatch", "superbatches",
                                             "loss", "positions", "stats") if k in obj}
                        except (ValueError, OSError):
                            pass  # A worker may still be writing its own report.
                    if stage == "selfplay" and self.free() < self.cfg["minFreeGB"] and self.run.is_dir():
                        # Datagen drains active workers and commits an append checkpoint.
                        (self.run / "STOP").touch(exist_ok=True)
                    if stage == "train":
                        rate = self.r["saveRate"]
                        for i in range(self.s["checkpoint"] + rate, self.r["superbatches"] + 1, rate):
                            if not (self.checkpoint(i) / "complete.json").exists():
                                break
                            self.s["checkpoint"] = i
                    self.s["progress"] = self.progress
                    self.save()
                    self.report("running")
            if code:
                raise RuntimeError(f"{script} exited {code}")

    def freeze_pools(self):
        frozen = self.s.get("pools")
        cmd = [self.args.shell, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
               "-File", str(Path(__file__).with_name("pools.ps1")), "-Pack", str(self.pack),
               "-Root", str(self.training_pool.parent)]
        if self.use_lc0:
            cmd.append("-Lc0")
        if frozen:
            cmd += ["-Given", "+".join(p["path"] for p in frozen)]
        result = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
        print(result.stdout, end="")
        if result.returncode:
            raise ValueError(result.stderr.strip() or "Pool selection failed")
        paths = [Path(base64.b64decode(line[9:], validate=True).decode("utf-8"))
                 for line in result.stdout.splitlines() if line.startswith("POOL_B64 ")]
        if self.training_pool / "positions-00.txt" not in paths:
            kind = "lc0" if self.use_lc0 else "V2 raw400"
            raise ValueError(f"Current cycle pool failed COMPLETE {kind} checks: {self.training_pool}")
        pools = []
        tick = time.monotonic()
        for path in paths:
            if "+" in str(path):
                raise ValueError(f"Pool path contains the trainer delimiter: {path}")
            h = hashlib.sha256()
            count = 0
            last = b""
            with path.open("rb") as stream:
                for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                    h.update(chunk)
                    count += chunk.count(b"\n")
                    last = chunk[-1:]
                    if time.monotonic() - tick >= 30:
                        self.report("checking pool hashes")
                        tick = time.monotonic()
            count += int(bool(last) and last != b"\n")
            if not count or count != read(path.parent / "stats.json")["positions"]:
                raise ValueError(f"Pool row count mismatch: {path}")
            pools.append(dict(path=str(path), sha256=h.hexdigest(), rows=count,
                              datasetId=read(path.parent / "metadata.json")["dataset_id"]))
        if frozen is not None:
            if pools != frozen:
                raise ValueError("Frozen training pools changed. Restore the original files to resume.")
            return
        rows = sum(p["rows"] for p in pools)
        share, passes = capped_mix(rows, self.r["share"], self.r["superbatches"],
                                   self.cfg.get("maxPassesPerRow", 8))
        self.s.update(pools=pools, poolRows=rows, actualShare=share, passesPerRow=passes)
        self.save()
        self.report("pools frozen")

    def prepare_mix(self):
        s, r = self.s, self.r
        if s.get("skippedStages"):
            print(r["name"], "skipping selfplay, check and label (selfplay=false)")
        elif not self.dry:
            self.freeze_pools()
        if s.get("actualShare") is None:
            print("Freeze every COMPLETE pool in", self.training_pool.parent,
                  "after label. Rows pending, share up to", r["share"],
                  "superbatches", r["superbatches"], "max passes per row", self.cfg.get("maxPassesPerRow", 8))
            return "pending-share", ["-Pool", "pending-frozen-pools"]
        share = format(s["actualShare"], ".6f").rstrip("0").rstrip(".")
        print(f"Pool rows {s['poolRows']}, share {share} (requested {r.get('share', 0)}), "
              f"superbatches {r['superbatches']}, passes per row {s['passesPerRow']:.6f}")
        pools = "+".join(p["path"] for p in s.get("pools", []))
        return share, ["-Pool", pools] if pools else []

    def play_pack(self, kind, commit=False):
        if not self.dry and not commit:
            self.recover_match(kind)
        print("Match directory", self.folder(kind))
        if commit:
            options = ["-AutoPromote", "-DecisionFile", self.state]
        elif kind == "measure":
            options = ["-Measure"]
        else:
            options = ["-ScreenOnly"]
            if kind == "confirm":
                options += ["-NoSprt", "-SkipBuild"]
            elif self.mapping[kind].exists():
                options += ["-SkipBuild"]
            if kind != "match" or not self.s.get("legacySeed"):
                options += ["-Srand", self.s["seeds"][kind]]
        self.command("commit" if commit else kind, "run_net_vs_net", "-New", self.candidate, "-Old",
                     self.release if kind == "measure" else self.s["best"], "-TC", "8+0.1", "-Pairs", 2000,
                     "-SharedPack", self.shared, "-LoopTag", f"net_{self.tag}_vs_{kind}",
                     "-FastChess", self.shared / "fastchess.exe", "-Book", self.shared / "8moves_v3.pgn",
                     "-Concurrency", self.cfg["threads"], *options)

    def match_result(self, kind):
        folder = self.folder(kind)
        result = summary(folder, kind == "confirm")
        cfg = self.recover_match(kind, finished=True)
        if not result or not cfg or result["games"] > 4000:
            raise ValueError("Missing completed match or autosave")
        if kind == "confirm" or result["verdict"].startswith("UNDECIDED:"):
            if result["games"] != 4000:
                raise ValueError("Missing full 4000 games")
        # The path in config.json alone cannot identify a replaced executable.
        settings = (folder/"settings.txt").read_text(errors="replace")
        engine_sha = digest(self.pack/"coach4-nnue.exe")
        if re.findall(r"exe sha256 ([a-f0-9]{64})", settings) != [engine_sha, engine_sha]:
            raise ValueError("Engine differs from the saved pack settings")
        bins = pentanomial.counts(cfg, self.s["candidateSha"], self.s["bestSha"], result["games"])
        result.update(pentanomial.evaluate(bins), srand=cfg["seed"],
                      summarySha=digest(folder/"SUMMARY.txt"), configSha=digest(folder/"config.json"))
        return result

    def match(self):
        s = self.s
        results = s["lastResults"]
        if "seeds" not in s:
            seed = 2*s["cycle"]+1
            if not self.dry and self.mapping["match"].exists():
                # e959212/fa113b1 let fastchess choose its own 64-bit seed.
                try:
                    seed = read(self.mapping["match"])["seed"]
                    s["legacySeed"] = True
                except (ValueError, KeyError):
                    if (self.folder("match")/"SUMMARY.txt").exists():
                        raise
                    preserve(self.folder("match"))
            second = 2*s["cycle"]+2
            s.update(seeds=dict(match=seed, confirm=second+int(second == seed)), matchNumber=1)
            for key in ("match", "confirm", "combined"):
                results.pop(key, None)
            if not self.dry:
                s["bookSha"] = digest(self.shared/"8moves_v3.pgn")
                self.save()
        if self.dry:
            self.play_pack("match")
            print("Only for undecided at 4000 games and LLR >= 1, fixed confirmation")
            self.play_pack("confirm")
            print("Only on H1 or combined LLR >= 1")
            self.play_pack("match", commit=True)
            return
        engine = self.pack/"coach4-nnue.exe"
        if digest(self.shared/"8moves_v3.pgn") != s["bookSha"]:
            raise ValueError("Opening book changed")
        if "engineSha" in s and digest(engine) != s["engineSha"]:
            raise ValueError("Match engine changed")
        for key in ("match", "confirm"):
            if key in results and self.match_result(key) != results[key]:
                raise ValueError("Completed match changed: " + key)
        if "decision" not in s:
            kind = "match" if s["matchNumber"] == 1 else "confirm"
            self.report("running")
            self.play_pack(kind)
            result = self.match_result(kind)
            if self.best_net()[1] != s["bestSha"] and not s.get("legacySeed"):
                raise ValueError("Best changed before the loop decision")
            if digest(self.shared/"8moves_v3.pgn") != s["bookSha"]:
                raise ValueError("Opening book changed during match")
            if kind == "match":
                s["engineSha"] = digest(engine)
                results[kind] = result
                promote = result["verdict"].startswith("PASS:")
                if s.get("legacySeed") and self.best_net()[1] == s["candidateSha"]:
                    # A pre-upgrade pack already committed this promotion.
                    s["legacyCommitted"] = True
                    promote = True
                elif result["verdict"].startswith("UNDECIDED:") and result["llr"] >= 1:
                    s.update(matchNumber=2, failures=0)
                    self.save()
                    self.progress = {}
                    self.report("saved")
                    return "repeat"
            else:
                if digest(engine) != s["engineSha"]:
                    raise ValueError("Confirmation engine changed")
                combined = pentanomial.combine(results["match"], result)
                results[kind] = result
                results["combined"] = combined
                promote = combined["llr"] >= 1
                combined["decision"] = "promote" if promote else "decline"
            s["decision"] = "promote" if promote else "decline"
            self.save()
            self.report("saved")
        self.finish_decision()

    def finish_decision(self):
        s = self.s
        if s["decision"] == "promote" and not s.get("legacyCommitted"):
            self.play_pack("match", commit=True)
        best, sha = self.best_net()
        if sha != (s["candidateSha"] if s["decision"] == "promote" else s["bestSha"]):
            raise ValueError("BEST_NET does not match the saved decision")
        s.update(promoted=sha == s["candidateSha"], currentBest=str(best))

    def execute(self, stage):
        c, r, s = self.cfg, self.r, self.s
        if not self.dry:
            _, sha = self.best_net()
            allowed = [s["bestSha"]]
            if stage in ("match", "history", "measure"):
                if digest(self.candidate) != s["candidateSha"]:
                    raise ValueError("Candidate changed")
                allowed.append(s["candidateSha"])
            if sha not in allowed or digest(Path(s["best"])) != s["bestSha"]:
                raise ValueError("Selected best changed outside this cycle")
            if stage == "measure" and digest(self.release) != c["releaseSha256"]:
                raise ValueError("Release net changed")
        if stage == "selfplay":
            extra = [] if self.dry else self.recover_run()
            if extra is not None:
                self.command(stage, "run_datagen", "-Repo", self.repo, "-Data", self.data,
                             "-BestNet", self.best, "-OutputRun", self.run, "-Pgn", self.run.with_suffix(".pgn"),
                             "-StockfishVersion", 19, "-SfNodes", 50000, "-Threads", c["threads"],
                             "-MaxPositions", c["positionsPerCycle"], *extra)
            if not self.dry and self.recover_run() is not None:
                raise ValueError("Self-play has not reached the requested position count")
        elif stage == "check":
            self.command(stage, "check_datagen_run", "-Run", self.run, "-Data", self.data)
        elif stage == "label":
            if not self.dry and self.pool.exists():
                try:
                    if not self.complete(self.pool) or not (self.pool / "positions-00.txt").stat().st_size:
                        raise ValueError("Unfinished pool")
                    read(self.pool / "metadata.json")
                    read(self.pool / "stats.json")
                except (ValueError, FileNotFoundError) as error:
                    print(error)
                    if self.use_lc0:
                        raise
                    preserve(self.pool)
            print("V2", self.repo / "coach4/datagen/maps/leela-raw-cp-v2.tsv", "|raw| <= 400 ->", self.pool)
            self.command(stage, "relabel_finetune_all", "-Data", self.data, "-OnlyRun", self.run.name)
            if not self.dry:
                if not self.complete(self.pool) or not (self.pool / "positions-00.txt").stat().st_size:
                    raise ValueError("No completed V2 pool")
                read(self.pool / "metadata.json")
                read(self.pool / "stats.json")
            if self.use_lc0:
                self.command(stage, "run_lc0_labels", "-Data", self.data)
        elif stage == "train":
            share, sources = self.prepare_mix()
            n = 0 if self.dry else self.recover_train()
            opts = ["-TrainOnly", "-BuildTrainer", "-Superbatches", r["superbatches"],
                    "-SaveRate", r["saveRate"], "-MinFreeGB", c["minFreeGB"]]
            if n:
                opts += ["-ResumeDir", self.checkpoint(n), "-StartBatch", n + 1]
            if n < r["superbatches"]:
                if r["type"] == "finetune":
                    if self.use_lc0:
                        opts.append("-Lc0")
                    if r.get("scoreOnly"):
                        opts.append("-ScoreOnly")
                    self.command(stage, "night_finetune", "-RunId", self.tag, "-Data", self.data,
                                 "-Datagen", self.repo, "-BestNetFile", self.best, "-Share", share,
                                 "-Lr", r["lr"], *sources, *opts)
                else:
                    files = "+".join(str(self.data / f"test80-2024-{month}-2tb7p.min-v2.v6.binpack")
                                     for month in r["months"])
                    self.command(stage, "night_train", "-Id", self.tag, "-Width", r["width"],
                                 "-Data", files, "-Out", self.out, *opts)
            if not self.dry:
                verify_checkpoint(self.candidate.parent)
                s["checkpoint"] = r["superbatches"]
                s["candidateSha"] = digest(self.candidate)
        elif stage == "match":
            return self.match()
        elif stage == "measure":
            if not (s["promoted"] or self.dry):
                return
            print("Only after promotion, print RELEASE DUE at >= 30 Elo")
            self.play_pack(stage)
            if not self.dry:
                result = summary(self.folder(stage), True)
                if not result:
                    raise RuntimeError("Pending fastchess match")
                result["releaseSha256"] = c["releaseSha256"]
                s["lastResults"][stage] = result
                if result["elo"] >= 30:
                    print("RELEASE DUE")
        elif stage == "history":
            note = ("Self-play share pending" if s.get("actualShare") is None else
                    f"Self-play share {s['actualShare']:.6f}, {s['poolRows']} rows, "
                    f"{s['passesPerRow']:.6f} passes per row")
            combined = s["lastResults"].get("combined")
            if "seeds" in s:
                note += f". srand {s['seeds']['match']}"
                if combined:
                    note += (f" and {s['seeds']['confirm']}. Combined Elo {combined['elo']:+.2f} "
                             f"+/- {combined['error']:.2f}, LLR {combined['llr']:.8f}, {combined['decision']}")
            note = self.history_note(note)
            for kind in (("match","confirm") if combined or self.dry else ("match",)):
                self.command(stage, "elo_history", "-HistoryDir", self.history,
                             "-FromMatch", self.folder(kind), "-Note", note, "-Quiet")
                if not self.dry:
                    with (self.history / "ELO-HISTORY.csv").open(encoding="utf-8-sig", errors="replace") as f:
                        if not any(row["Id"] == self.folder(kind).name and note in row["Note"]
                                   for row in csv.DictReader(f)):
                            raise ValueError("ELO-HISTORY missing completed match")

    def history_note(self, note):
        return note

    def run(self):
        self.load()
        if not self.dry and self.status.exists():
            try:
                read(self.status)
            except ValueError:
                preserve(self.status)
        if self.dry:
            print("DRY RUN. No writes or launches. Three idle minutes. State and status:", self.root)
            print("Config", self.args.config, "minimum free GB", self.cfg["minFreeGB"])
            print("Pointer", self.best, "release", self.release, "stop file", self.stop)
            if not self.s or self.s["stage"] == "done":
                self.new_cycle(self.s.get("cycle", 0) + 1)
            print("Best", self.s["best"], "resume at", self.s["stage"], "rotation", self.cfg["recipes"])
            print("Checkpoint destination", self.candidate.parent, "history", self.history)
            print("Leela sources", self.data / "test80-2024-01-jan-2tb7p.min-v2.v6.binpack",
                  self.data / "test80-2024-02-feb-2tb7p.min-v2.v6.binpack")
            for stage in STAGES[STAGES.index(self.s["stage"]):-1]:
                self.execute(stage)
            return
        if self.s and self.s["stage"] == "match" and self.s["failures"] < 2 and self.best_net()[1] == self.s["bestSha"]:
            try:
                verify_checkpoint(self.candidate.parent)
                if digest(self.candidate) != self.s["candidateSha"]:
                    raise ValueError("Candidate hash mismatch")
            except (FileNotFoundError, KeyError, ValueError) as e:
                print("Returning to training checkpoint:", e)
                preserve(self.candidate.parent)
                preserve(self.folder("match"))
                preserve(self.folder("confirm"))
                for key in ("seeds","legacySeed","engineSha","decision","matchNumber"):
                    self.s.pop(key, None)
                self.s.update(stage="train", checkpoint=0)
                self.save()
        if self.s and self.args.retry_failed and self.s["failures"] >= 2:
            self.s["failures"] = 0
            self.save()
        if self.s and self.s["failures"] >= 2:
            raise RuntimeError(f"Stopped after two failures: {self.s['errors'][-1]}")
        while True:
            if self.stopping() or not self.idle():
                return
            if not self.s or self.s["stage"] == "done":
                self.new_cycle(self.s.get("cycle", 0) + 1)
            first = True
            while self.s["stage"] != "done":
                if self.stopping() or (not first and self.busy() and not self.idle()):
                    return
                first = False
                stage = self.s["stage"]
                self.progress = {}
                self.report("running")
                try:
                    if self.execute(stage) == "repeat":
                        continue
                except Exception as e:
                    msg = f"{stage}: {e}"
                    print(msg, file=sys.stderr)
                    if self.free() < self.cfg["minFreeGB"]:
                        self.report("Low free space")
                        return
                    self.s["failures"] += 1
                    self.s["errors"].append(msg)
                    self.save()
                    self.report("failed")
                    if self.s["failures"] >= 2:
                        raise RuntimeError(f"Stopped after two failures: {msg}") from e
                    if not self.idle():
                        return
                    continue
                self.s.update(stage=STAGES[STAGES.index(stage) + 1], failures=0, progress={})
                self.save()
                self.report("saved")
            self.report("complete")
            print("Cycle completed", self.s["cycle"])
            if self.args.once:
                return


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--config", type=Path, required=True)
    parser.add_argument("--shell", required=True)
    parser.add_argument("--parent", type=int, required=True)
    parser.add_argument("--retry-failed", action="store_true")
    parser.add_argument("--once", action="store_true")
    parser.add_argument("--approved", action="store_true")
    args = parser.parse_args()
    loop = Loop(args)
    if loop.dry:
        loop.run()
        return
    supervise(args.parent)
    loop.root.mkdir(exist_ok=True)
    try:
        instance = lock(loop.root / "loop.lock")
    except OSError as exc:
        raise RuntimeError("Cannot acquire loop lock. Another instance may be running.") from exc
    with instance:
        while not loop.stopping():
            try:
                shared = lock(loop.shared / "history-sprt.lock")
                break
            except PermissionError:
                loop.report("waiting for history lock")
                time.sleep(POLL)
        else:
            return
        with shared:
            loop.run()


if __name__ == "__main__":
    main()
