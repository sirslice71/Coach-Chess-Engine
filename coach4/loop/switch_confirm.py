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
    print("Requesting stop at the next stage boundary. Waiting for loop.lock.",flush=True)
    with stop.open("x") as f:
        f.write(token)
    try:
        while True:
            if stop.read_text() != token:
                raise RuntimeError("STOP_LOOP changed externally")
            try:
                handle = lock(root/"loop.lock")
            except PermissionError:
                time.sleep(1)
                continue
            with handle:
                state = journal(root)
                if state["stage"] != "done" and state["config"] != digest(config):
                    raise RuntimeError("Rotation config differs from the running cycle")
                if state["failures"] >= 2:
                    raise RuntimeError("Resolve the failed stage before restarting")
                switch()
                return
    finally:
        if stop.exists() and stop.read_text() == token:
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
        if git("branch","--show-current") not in ("", "codex/coach4-loop"):
            raise RuntimeError("Unexpected source branch")
        if git("status","--porcelain","--untracked-files=no"):
            raise RuntimeError("Tracked changes present. Refusing to switch.")
        if digest(config) != expected:
            raise RuntimeError("Rotation config changed during the wait")
        git("fetch","--no-tags","origin",f"refs/heads/{BRANCH}:refs/remotes/origin/{BRANCH}")
        git("merge-base","--is-ancestor","HEAD","origin/"+BRANCH)
        if git("ls-tree","--name-only","origin/"+BRANCH,"--","coach4/loop/loop-config-rotation3.json"):
            raise RuntimeError("Target would replace the rotation file")
        git("switch","--detach","origin/"+BRANCH)
        if digest(config) != expected:
            raise RuntimeError("Unexpected configuration change after switch")

    at_boundary(root,config,switch)
    command = ["powershell.exe","-NoProfile","-ExecutionPolicy","Bypass","-File",
               str(config.with_name("run_loop.ps1")),"-SirApproved","-Config",str(config)]
    raise SystemExit(subprocess.call(command,cwd=repo))


if __name__ == "__main__":
    main()
