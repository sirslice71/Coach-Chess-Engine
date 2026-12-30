"""Run from the isolated SMP checkout. Never interrupt a loop stage."""
from pathlib import Path
import subprocess
import sys
import time
import uuid

SOURCE = Path(__file__).resolve().parents[2]
SHELL = ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]


def git(repo, *args):
    return subprocess.check_output(["git", "-C", str(repo), *args], text=True).strip()


def checkout(source, dest, revision):
    if not dest.exists():
        git(source, "worktree", "add", "--detach", str(dest), revision)
    else:
        if (Path(git(dest, "rev-parse", "--show-toplevel")).resolve() != dest.resolve()
                or git(dest, "rev-parse", "--path-format=absolute", "--git-common-dir")
                != git(source, "rev-parse", "--path-format=absolute", "--git-common-dir")
                or git(dest, "status", "--porcelain", "--untracked-files=no")):
            raise RuntimeError("Expected a clean SMP worktree of the same repository")
        if git(dest, "branch", "--show-current") not in ("", "codex/coach4-smp"):
            raise RuntimeError("Unexpected branch in SMP worktree")
        git(dest, "merge-base", "--is-ancestor", "HEAD", revision)
        git(dest, "switch", "--no-overwrite-ignore", "--detach", revision)
    if git(dest, "rev-parse", "HEAD") != revision:
        raise RuntimeError("SMP checkout changed")


def run_pack(dest):
    subprocess.run([*SHELL, str(dest/"coach4/pack/run_smp.ps1"), "-Pairs", "500"],
                   cwd=dest, check=True)


def main(loop=Path("G:/coach4-loop"), dest=Path("G:/coach4-smp"), source=SOURCE):
    # Reuse the live confirm controller's lock and checksummed journal reader.
    scripts = loop/"coach4/loop"
    sys.path.insert(0, str(scripts))
    from controller import digest, lock, read
    from switch_confirm import journal

    config = scripts/"loop-config-rotation3.json"
    expected = digest(config)
    settings = read(config)
    if Path(settings["worktree"]).resolve() != loop.resolve():
        raise RuntimeError("Wrong loop worktree in rotation config")
    root = Path(settings["dataRoot"])/"coach4-loop"
    marker = root/"STOP_LOOP"
    token = "smp-"+uuid.uuid4().hex
    revision = git(source, "rev-parse", "HEAD")
    print("Planned 1000 games at 8+0.1. Waiting for a completed cycle and",root/"loop.lock",flush=True)
    requested = False
    previous = None
    try:
        while True:
            if marker.exists() and not requested:
                raise RuntimeError("Existing STOP_LOOP left untouched")
            if requested and marker.read_text() != token:
                raise RuntimeError("STOP_LOOP changed")
            row = journal(root)
            current = row["cycle"], row["stage"]
            if current != previous:
                print("Cycle", *current, flush=True)
                previous = current
            if row["stage"] == "done" and not requested:
                # The nonstop loop waits three idle minutes before new_cycle.
                with marker.open("x") as f:
                    f.write(token)
                requested = True
            try:
                handle = lock(root/"loop.lock")
            except PermissionError:
                time.sleep(1 if requested else 5)
                continue
            with handle:
                if not requested or journal(root)["stage"] != "done":
                    raise RuntimeError("Loop stopped with unfinished work. Match not started.")
                if digest(config) != expected or marker.read_text() != token:
                    raise RuntimeError("Rotation config or stop request changed")
                checkout(source, dest, revision)
                run_pack(dest)
                if digest(config) != expected or marker.read_text() != token:
                    raise RuntimeError("Rotation config or stop request changed during pack")
                break
    finally:
        if requested and marker.exists() and marker.read_text() == token:
            marker.unlink()
    return subprocess.call([*SHELL, str(scripts/"run_loop.ps1"), "-SirApproved", "-Config", str(config)], cwd=loop)


if __name__ == "__main__":
    sys.exit(main())
