"""One fixed three-way comparison. No loop cycle allocation or label generation."""
import argparse
import os
from pathlib import Path
import sys
import time

from controller import Loop, digest, lock, read, supervise, verify_checkpoint, capped_mix

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "lc0"))
from pools import verify, TEXT
from teacher import ENGINE, NET

BASE = "6fd73776"
CYCLES = (16, 17, 19)
SEED = 20261223
TRIAL = 161719


def rank(record):
    results = record["lastResults"]
    result = results.get("combined", results["match"])
    return result["elo"], result["llr"]


class Trial(Loop):
    def __init__(self, args):
        super().__init__(args)
        self.root = self.data / "coach4-lc0-train"
        self.state = self.root / "loop-state.json"
        self.backup = self.root / "loop-state.backup.json"
        self.status = self.root / "trial-status.json"
        self.stop = self.root / "STOP_TRIAL"
        self.recipes = self.cfg["recipes"]
        if [r["name"] for r in self.recipes] != ["lc0", "lc0-score", "sf-control"]:
            raise ValueError("Trial requires all three recipes in order")
        for i, r in enumerate(self.recipes):
            if (r.get("labels", "sf") != ("sf" if i == 2 else "lc0")
                    or r.get("scoreOnly", False) != (i == 1)
                    or (r["lr"], r["share"], r["superbatches"], r["saveRate"]) != ("0.00001", .03, 8, 1)
                    or self.cfg["maxPassesPerRow"] != 8):
                raise ValueError("Expected unchanged ft3 comparison settings")
        self.trainer = self.repo / "coach4/trainer/target/release/coach4-trainer.exe"

    def labels(self):
        found = []
        for cycle in CYCLES:
            pattern = f"run-loop-{cycle:06}-*-leela-v2-raw400"
            matches = list((self.data / "selfplay-lc0").glob(pattern))
            if len(matches) > 1:
                raise ValueError(f"Ambiguous cycle {cycle}: {matches}")
            if matches and not self.complete(matches[0]):
                # The writer only publishes a folder by renaming it after COMPLETE.
                raise ValueError(f"lc0 cycle {cycle} is not COMPLETE: {matches[0]}")
            if not matches:
                raise FileNotFoundError(f"lc0 cycle {cycle} is not COMPLETE ({pattern})")
            found.append(matches[0])
        return found

    def inputs(self):
        # Verify row-by-row projection and provenance, then use the original
        # fine-tune gate for BOTH families before allowing even the first run.
        groups = {"lc0": [], "sf": []}
        for dest in self.labels():
            source = verify(dest, ENGINE, NET)
            for key, folder in (("lc0", dest), ("sf", source)):
                groups[key].append(dict(path=str(folder / TEXT), sha256=digest(folder / TEXT),
                                        rows=read(folder / "stats.json")["positions"],
                                        datasetId=read(folder / "metadata.json")["dataset_id"]))
        for key, group in groups.items():
            if [p["rows"] for p in group] != [p["rows"] for p in groups["sf"]]:
                raise ValueError("Different row counts")
            self.use_lc0 = key == "lc0"
            self.training_pool = Path(group[0]["path"]).parent
            self.s["pools"] = group
            self.freeze_pools()
        return groups

    def baseline(self, net, sha):
        for root in ("finetune-tests", "checkpoints-night"):
            for q in sorted((self.data / root).rglob("quantised.bin")):
                if q.stat().st_size == net.stat().st_size and digest(q) == sha:
                    verify_checkpoint(q.parent)
                    return q.parent
        raise ValueError("Missing original checkpoint for " + sha)

    def fingerprint(self, checkpoint):
        verify_checkpoint(checkpoint)
        files = [checkpoint / "complete.json", self.shared / "8moves_v3.pgn",
                 self.shared / "fastchess.exe"]
        files.extend(self.data / f"test80-2024-{month}-2tb7p.min-v2.v6.binpack"
                     for month in ("01-jan", "02-feb"))
        return {str(f): digest(f) for f in files}

    def select(self, record):
        self.s.update(record)
        self.paths()
        self.progress = {}

    def arm(self, index):
        s = self.s
        for key in ("candidateSha", "decision", "seeds", "matchNumber", "progress"):
            s.pop(key, None)
        recipe = self.recipes[index]
        self.select(dict(recipe=recipe, stage="train", checkpoint=0, lastResults={},
                         pools=s["groups"][recipe.get("labels", "sf")]))
        if (any(self.out.glob(self.tag + "-*")) or self.mapping["train"].exists()
                or any(self.folder(k).exists() for k in ("match", "confirm"))):
            raise ValueError("Existing trial outputs without journal for " + self.tag)
        self.save()

    def start(self):
        net, sha = self.best_net()
        if not sha.startswith(BASE):
            raise ValueError("BEST_NET must still be " + BASE)
        cp = self.baseline(net, sha)
        groups = self.inputs()
        rows = sum(item["rows"] for item in groups["lc0"])
        share, passes = capped_mix(rows, .03, 8, 8)
        self.s = dict(cycle=TRIAL, config=self.signature, sequence=0, best=str(net), bestSha=sha,
                      init=str(cp), fingerprints=self.fingerprint(cp), groups=groups, seed=SEED,
                      actualShare=share, poolRows=rows, passesPerRow=passes, records=[],
                      errors=[], failures=0, promoted=False, skippedStages=["selfplay","check","label"])
        self.arm(0)

    def check_inputs(self):
        s = self.s
        if (self.best_net()[1] != s["bestSha"] or digest(Path(s["best"])) != s["bestSha"]
                or s["seed"] != SEED or self.fingerprint(Path(s["init"])) != s["fingerprints"]):
            raise ValueError("Trial baseline, seed, book, fastchess or training files changed")
        before = s["pools"]
        if self.inputs() != s["groups"]:
            raise ValueError("Trial pools changed")
        s["pools"] = before
        self.paths()

    def command(self, stage, script, *params):
        s = self.s
        if stage == "train":
            params += ("-FromCheckpoint", s["init"], "-Seed", s["seed"])
            if "trainerSha" in s:
                if digest(self.trainer) != s["trainerSha"]:
                    raise ValueError("Trial trainer changed")
                params = tuple(x for x in params if x != "-BuildTrainer")
        if stage == "match" and "engineSha" in s and "-SkipBuild" not in params:
            params += ("-SkipBuild",)
        super().command(stage, script, *params)

    def finish_decision(self):
        if self.best_net()[1] != self.s["bestSha"]:
            raise ValueError("BEST_NET changed during screening")

    def history_note(self, note):
        outcome = "qualified" if self.s["decision"] == "promote" else "declined"
        if self.s["promoted"]:
            outcome = "selected and promoted"
        return note.replace(", promote", ", qualified") + f". Trial {self.r['name']} {outcome}"

    def finish(self):
        s = self.s
        records = s["records"]
        if [x["recipe"] for x in records] != self.recipes:
            raise ValueError("Incomplete trial")
        for record in records:
            self.select(record)
            verify_checkpoint(self.candidate.parent)
            if digest(self.candidate) != s["candidateSha"] or digest(Path(s["best"])) != s["bestSha"]:
                raise ValueError("Trial net changed")
            for k in ("match", "confirm"):
                if k in s["lastResults"] and self.match_result(k) != s["lastResults"][k]:
                    raise ValueError("Completed match changed")
            print(self.r["name"], "Elo, LLR", rank(record), "qualified", s["decision"] == "promote")
        winner = max((x for x in records if x["decision"] == "promote"), key=rank, default=None)
        if winner:
            self.select(winner)
            name = self.r["name"]
            if s.get("winner", name) != name or self.best_net()[1] not in (s["bestSha"], s["candidateSha"]):
                raise ValueError("Trial selection changed")
            s.update(stage="match", winner=name)
            self.save()
            self.play_pack("match", commit=True)
            best, sha = self.best_net()
            if sha != s["candidateSha"]:
                raise ValueError("Promotion incomplete")
            s.update(promoted=True, currentBest=str(best))
            self.execute("history")
        s["stage"] = "done"
        self.save()
        self.report("finished")
        print("Trial complete. Winner:", s.get("winner", "none"))

    def run_trial(self):
        if not self.s:
            self.start()
        elif not self.s.get("finalizing"):
            self.check_inputs()
        s = self.s
        while not self.stopping():
            if s.get("finalizing"):
                return self.finish()
            stage = s["stage"]
            self.progress = {}
            self.report("running")
            print(self.tag, stage, "baseline", s["bestSha"])
            if stage == "match" and digest(self.shared / "fastchess.exe") != s["fingerprints"][str(self.shared / "fastchess.exe")]:
                raise ValueError("Trial fastchess changed")
            self.execute(stage)
            if stage == "train":
                s.update(stage="match", trainerSha=digest(self.trainer))
            elif stage == "match":
                if "decision" in s:
                    s["stage"] = "history"
            elif stage == "history":
                keys = ("recipe", "candidateSha", "lastResults", "decision", "pools",
                        "seeds", "matchNumber", "bookSha", "engineSha")
                s["records"].append({k:s[k] for k in keys})
                if len(s["records"]) < len(self.recipes):
                    self.arm(len(s["records"]))
                    self.check_inputs()
                    continue
                s["finalizing"] = True
            else:
                raise ValueError("Unexpected trial stage")
            self.save()

    def launch(self):
        self.load()
        if self.s.get("stage") == "done":
            print("Already finished. Winner:", self.s.get("winner", "none"))
            return
        while not self.stopping():
            try:
                if not self.s.get("finalizing"):
                    self.labels()
                break
            except FileNotFoundError as e:
                if not self.args.wait or self.s:
                    raise
                print("Waiting for labels.", e)
                time.sleep(60)
        path = self.shared / "history-sprt.lock"
        print("Waiting for", path)
        while not self.stopping():
            try:
                handle = lock(path)
                break
            except PermissionError:
                time.sleep(10)
        else:
            return
        with handle:
            if self.idle():
                self.run_trial()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--approved", action="store_true", required=True)
    parser.add_argument("--wait", action="store_true")
    parser.add_argument("--parent", type=int, required=True)
    parser.add_argument("--shell", required=True)
    args = parser.parse_args()
    args.config = HERE / "trial.json"
    trial = Trial(args)
    if trial.repo != HERE.parents[1]:
        raise ValueError("Run from the dedicated trial checkout")
    supervise(args.parent)
    os.environ["COACH_LC0_TRIAL_DIR"] = str(trial.root)
    os.environ["CARGO_TARGET_DIR"] = str(trial.repo / "coach4/trainer/target")
    trial.root.mkdir(exist_ok=True)
    with lock(trial.root / "trial.lock"):
        trial.launch()
