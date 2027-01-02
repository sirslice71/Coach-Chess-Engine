"""One-time cycle 20 handoff. Use python -B to keep dry runs read-only."""
import argparse
import importlib.util
import msvcrt
import os
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace

BASE = "6fd73776"


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def acquire(path, apply):
    # Never create a lock file for a preview. Both were used by cycle 20.
    handle = path.open("a+b" if apply else "r+b")
    try:
        handle.seek(0)
        msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
        return handle
    except OSError:
        handle.close()
        raise


def main(apply=False, repo=Path("G:/coach4-loop"), data=Path("G:/nnue-data"),
         shared=Path("G:/coach4/coach4/pack"), step=lambda name: None):
    sys.dont_write_bytecode = True
    folder = repo / "coach4/loop"
    config = folder / "loop-config-rotation3.json"
    sys.path.insert(0, str(folder))
    spec = importlib.util.spec_from_file_location("rotation_controller", folder/"controller.py")
    ctl = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ctl)
    loop = ctl.Loop(SimpleNamespace(config=config, approved=False))
    require((loop.repo,loop.data,loop.shared) == (repo.resolve(),data.resolve(),shared.resolve()),
            "Wrong rotation paths")
    archive = data/"coach4-trial-handoff"/"cycle-20"
    plan = archive/"plan.json"
    ready = archive/"ready.json"
    command = ["powershell.exe","-NoProfile","-ExecutionPolicy","Bypass","-File",
               str(folder/"run_loop.ps1"),"-SirApproved","-Config",str(config)]

    def read(path):
        doc = ctl.read(path)
        require(doc.pop("checksum") == loop.checksum(doc), f"Invalid checksum {path}")
        return doc

    def write(path, doc):
        ctl.atomic(path, dict(doc,checksum=loop.checksum(doc)))
        require(read(path) == doc, f"Failed verification {path}")
        step(path.name)

    with acquire(loop.root/"loop.lock", apply), acquire(shared/"history-sprt.lock", apply):
        trial = data/"coach4-lc0-train"
        state = read(trial/"loop-state.json")
        require(state == read(trial/"loop-state.backup.json") and state["stage"] == "done"
                and state["cycle"] == 161719 and state["bestSha"].startswith(BASE),
                "Trial not complete or journals disagree")
        promote = state["promoted"]
        sha = loop.best_net()[1]
        require(sha == (state["candidateSha"] if promote else state["bestSha"])
                and bool(state.get("winner")) == promote, "BEST_NET does not match the trial")
        journals = [loop.state, loop.backup]
        live = [read(f) for f in journals]
        recipe = loop.cfg["recipes"][19 % len(loop.cfg["recipes"])]
        for doc in live:
            require(doc["cycle"] == 20 and doc["stage"] == "selfplay"
                    and doc["config"] == loop.signature and doc["recipe"] == recipe,
                    "Expected cycle 20 selfplay and unchanged rotation3 config")
        saved = read(plan) if plan.exists() else None
        old = saved["old"] if saved else live[0]
        require(old["bestSha"] == state["bestSha"] and old["failures"] < 2,
                "Unexpected prior baseline or failed cycle")
        loop.s = old.copy()
        loop.paths()
        run = loop.run
        files = [run] + [run.with_suffix(s) for s in (".pgn",".pgn.pending.json",".pgn.state.json")]
        stops = [loop.stop] + ([] if promote else [run/"STOP"])
        if saved:
            require(saved["trial"] == loop.checksum(state), "Trial changed since handoff")
        else:
            require(live[0] == live[1] and run.is_dir(), "Missing interrupted run or inconsistent journals")
            require(not archive.exists() or all(p.name == "plan.json.tmp" for p in archive.iterdir()),
                    "Unrecognized existing archive")
            saved = dict(old=old, trial=loop.checksum(state),
                         files=[p.name for p in files if p.exists()],
                         stops={p.name:p.stat().st_mtime_ns for p in stops if p.exists()})
        expected = old
        if promote:
            loop.new_cycle(20)  # dry preview from the original rotation controller
            expected = dict(loop.s, sequence=old["sequence"]+1)
            require(expected["stage"] == "selfplay" and expected["bestSha"] == sha,
                    "New cycle preview failed")
        require(all(d in (old,expected) for d in live), "Rotation already advanced")
        for f in stops:
            if f.exists():
                require(f.is_file() and not f.read_bytes().strip() and not f.is_symlink()
                        and saved["stops"].get(f.name) == f.stat().st_mtime_ns,
                        f"Unrecognized or changed stop request {f}")
        print("Archive", archive, "baseline", sha)
        print("Reinitialize cycle 20" if promote else "Resume cycle 20", run)
        print("Archive stop markers if present:", *stops)
        print(subprocess.list2cmdline(command))
        if not apply:
            print("Dry run only. No writes or launches.")
            return
        if not plan.exists():
            archive.mkdir(parents=True, exist_ok=True)
            write(plan, saved)
        if not ready.exists():
            if promote:
                for f in journals:
                    copy = archive/f.name
                    if not copy.exists():
                        require(read(f) == old, "Original journal unavailable")
                        # Atomic byte-for-byte copy, never replace a completed backup.
                        tmp = copy.with_suffix(".tmp")
                        with tmp.open("wb") as dst:
                            dst.write(f.read_bytes())
                            dst.flush()
                            os.fsync(dst.fileno())
                        tmp.rename(copy)
                        step(f.name)
                    require(read(copy) == old, "Bad archived journal")
                for f in files:
                    dest = archive/f.name
                    if f.name not in saved["files"]:
                        require(not f.exists(), f"Unexpected new file {f}")
                        continue
                    require(f.exists() != dest.exists(), f"Missing or conflicting archive {f}")
                    if f.exists():
                        f.rename(dest)
                        step(f.name)
                if live != [expected,expected]:
                    loop.s = old.copy()
                    loop.dry = False
                    loop.new_cycle(20)
                    step("new_cycle")
            else:
                require(run.is_dir(), "Missing original run")
            for f in stops:
                if f.exists():
                    f.rename(archive/f.name)
                    step(f.name)
            require(all(read(f) == expected for f in journals), "Journal verification failed")
            write(ready, dict(plan=loop.checksum(saved)))
        require(read(ready)["plan"] == loop.checksum(saved)
                and all(read(f) == expected for f in journals)
                and not any(f.exists() for f in stops)
                and loop.best_net()[1] == sha and ctl.digest(config) == loop.signature,
                "Handoff changed before restart")
    # The unmodified launcher takes both locks itself. A concurrent launch
    # cannot start a second loop. Never re-archive after the ready marker.
    step("restart")
    return subprocess.call(command,cwd=repo)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--apply", action="store_true")
    raise SystemExit(main(parser.parse_args().apply))
