"""Run from the separate confirmation checkout, never from the live checkout."""
import subprocess
import time
import uuid
from pathlib import Path

from controller import Loop, digest, lock, read

BRANCH = "codex/coach4-loop-confirm"


def journal(root):
    records = []
    for name in ("loop-state.json","loop-state.backup.json"):
        try:
            row = read(root/name)
            if row.pop("checksum") == Loop.checksum(row):
                records.append(row)
        except (ValueError,KeyError,FileNotFoundError):
            pass
    if not records:
        raise RuntimeError("No verified cycle journal. Refusing to switch.")
    return max(records,key=lambda item:item["sequence"])


def at_boundary(root, config, switch):
    stop = root/"STOP_LOOP"
    token = "switch-confirm-"+uuid.uuid4().hex
    requested = False
    print("Waiting for the end of the current cycle and release of loop.lock.",flush=True)
    try:
        while True:
            if not requested and stop.exists():
                raise RuntimeError("Existing STOP_LOOP left untouched")
            try:
                handle = lock(root/"loop.lock")
            except PermissionError:
                if not requested and journal(root)["stage"] == "done":
                    with stop.open("x") as f:
                        f.write(token)
                    requested = True
                time.sleep(1)
                continue
            with handle:
                state = journal(root)
                retry = (state["stage"] == "selfplay" and state["failures"] >= 2 and
                         (state["cycle"] == 4 and state["errors"][-1] == "selfplay: run_datagen exited 1"
                          or "Teacher must report id name Stockfish 19" in state["errors"][-1]))
                if state["stage"] != "done" and not (retry and state["config"] == digest(config)):
                    raise RuntimeError("Loop stopped mid-cycle. Resume the original configuration before switching.")
                if requested and stop.read_text() != token:
                    raise RuntimeError("STOP_LOOP changed externally")
                switch()
                return retry
    finally:
        if requested and stop.exists() and stop.read_text() == token:
            stop.unlink()


def main(repo=Path("G:/coach4-loop")):
    config = repo/"coach4/loop/loop-config-rotation3.json"
    settings = read(config)
    if Path(settings["worktree"]).resolve() != repo.resolve():
        raise RuntimeError("Rotation config points at a different checkout")
    root = Path(settings["dataRoot"])/"coach4-loop"
    expected = digest(config)

    def git(*args):
        return subprocess.check_output(["git","-C",str(repo),*args],text=True).strip()

    def switch():
        if git("branch","--show-current") != "codex/coach4-loop":
            raise RuntimeError("Unexpected source branch")
        if git("status","--porcelain","--untracked-files=no"):
            raise RuntimeError("Tracked changes present. Refusing to switch.")
        if digest(config) != expected:
            raise RuntimeError("Rotation config changed during the wait")
        git("fetch","--no-tags","origin",f"refs/heads/{BRANCH}:refs/remotes/origin/{BRANCH}")
        git("merge-base","--is-ancestor","HEAD","origin/"+BRANCH)
        git("switch","--track","-c",BRANCH,"origin/"+BRANCH)
        if digest(config) != expected:
            raise RuntimeError("Unexpected configuration change after switch")

    retry = at_boundary(root,config,switch)
    command = ["powershell.exe","-NoProfile","-ExecutionPolicy","Bypass","-File",
               str(config.with_name("run_loop.ps1")),"-SirApproved","-Config",str(config)]
    if retry:
        command.append("-RetryFailed")
    raise SystemExit(subprocess.call(command,cwd=repo))


if __name__ == "__main__":
    main()
