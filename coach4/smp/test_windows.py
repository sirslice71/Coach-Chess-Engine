"""Hosted handoff, worktree and UCI protocol fixtures. No match or loop."""
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch
import sys
import threading
import time

import between_cycles as handoff

sys.path.insert(0, "loop-fixture/coach4/loop")
from controller import atomic, lock, Loop
sys.path.insert(0, "coach3/scripts")
from verify_coach2_uci import Engine
from uci_batch import uci_batch


def handoff_test(root):
    source = root/"source"
    source.mkdir()
    git = handoff.git
    git(source, "init", "-b", "codex/coach4-smp")
    def commit():
        git(source, "-c", "user.name=CI", "-c", "user.email=ci@example.org",
            "commit", "--allow-empty", "-m", "test")
    commit()
    dest = root/"new worktree"
    loop = root/"loop"
    config = loop/"coach4/loop/loop-config-rotation3.json"
    config.parent.mkdir(parents=True)
    atomic(config,dict(dataRoot=str(root),worktree=str(loop)))
    before = config.read_bytes()
    state = root/"coach4-loop"
    state.mkdir()
    marker = state/"STOP_LOOP"

    def save(stage):
        row=dict(stage=stage,sequence=1,cycle=4)
        atomic(state/"loop-state.json",dict(row,checksum=Loop.checksum(row)))

    def active():
        with lock(state/"loop.lock"):
            save("history")
            ready.set()
            time.sleep(.5)
            assert not marker.exists()
            save("done")
            for _ in range(200):
                if marker.exists():
                    return
                time.sleep(.1)
            raise AssertionError("no stop")

    def pack(where):
        assert marker.exists() and where==dest
        assert git(dest,"rev-parse","HEAD")==git(source,"rev-parse","HEAD")
        assert git(dest,"branch","--show-current")==""
        try:
            with lock(state/"loop.lock"):
                raise AssertionError("missing loop lock")
        except PermissionError:
            pass

    ready=threading.Event()
    worker=threading.Thread(target=active)
    worker.start()
    assert ready.wait(5)
    for _ in range(2):
        with patch.object(handoff,"run_pack",side_effect=pack) as match, \
             patch.object(handoff.subprocess,"call",return_value=0) as restart:
            assert handoff.main(loop,dest,source)==0
            worker.join()
            match.assert_called_once_with(dest)
            args=restart.call_args.args[0]
            assert args[-3:]==["-SirApproved","-Config",str(config)] and "-Once" not in args
            assert not marker.exists() and before==config.read_bytes()
        commit()


with TemporaryDirectory() as tmp:
    handoff_test(Path(tmp))

exe = str(Path("speed-uci.exe").resolve())
commands = ["uci","setoption name OpeningVariety value false","isready"]
for depth in (5,6,7):
    commands.extend(["ucinewgame","position startpos",f"go depth {depth}","isready"])
lines = uci_batch(exe, commands, 60).splitlines()
assert [x.split()[2] for x in lines if x.startswith("info depth ")]==["5","6","7"]
engine=Engine(exe)
try:
    for cmd in ("go depth 6","go infinite","go ponder","go depth 5"):
        lines=engine.ask(cmd)
        assert lines[-1].startswith("bestmove ")
        if "depth" in cmd:
            assert lines[0].startswith("info "+cmd[3:]+" ")
finally:
    engine.close()

# The hosted service has no interactive console. Give the probe its own.
import subprocess
result = subprocess.run([*handoff.SHELL, "coach4/smp/test_pack.ps1"], timeout=90,
                        creationflags=subprocess.CREATE_NEW_CONSOLE, capture_output=True)
print(result.stdout.decode(errors="replace"))
print(result.stderr.decode(errors="replace"))
result.check_returncode()
