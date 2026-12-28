"""Windows CI with a temporary local Git remote and a stubbed launcher."""
from pathlib import Path
from tempfile import TemporaryDirectory
import threading
import time

from controller import atomic, digest, lock, Loop
from switch_confirm import at_boundary, main, BRANCH
import subprocess
from unittest.mock import patch

with TemporaryDirectory() as tmp:
    root = Path(tmp)
    config = root/"rotation.json"
    config.write_text("{}")
    def save(stage, failures=0):
        row=dict(cycle=4,stage=stage,sequence=1,failures=failures,config=digest(config),
                 errors=["selfplay: run_datagen exited 1"])
        atomic(root/"loop-state.json",dict(row,checksum=Loop.checksum(row)))

    stop=root/"STOP_LOOP"
    attempts=[]
    def switch():
        attempts.append(1)
    def old_loop():
        with lock(root/"loop.lock"):
            ready.set()
            time.sleep(1.2)
            assert not stop.exists()
            save("done")
            for _ in range(60):
                if stop.exists():
                    assert not attempts
                    return
                time.sleep(.1)
            raise RuntimeError("No switch request")
    save("train")
    ready=threading.Event()
    t=threading.Thread(target=old_loop)
    t.start()
    assert ready.wait(5)
    assert not at_boundary(root,config,switch)
    t.join()
    assert attempts==[1] and not stop.exists()
    for stage in ["train","match","history"]:
        save(stage)
        try:
            at_boundary(root,config,switch)
        except RuntimeError:
            pass
        else:
            raise AssertionError(stage)
    save("selfplay",2)
    assert at_boundary(root,config,switch)
    assert attempts==[1,1]

    # Exercise the actual Git and launcher arguments with no live engine or network.
    remote = root/"remote"
    repo = root/"working tree"
    remote.mkdir()
    def git(where,*args):
        return subprocess.check_output(["git","-C",str(where),*args],text=True).strip()
    git(remote,"init","-b","codex/coach4-loop")
    git(remote,"-c","user.name=CI","-c","user.email=ci@example.org","commit","--allow-empty","-m","base")
    git(remote,"branch",BRANCH)
    git(root,"clone",str(remote),str(repo))
    config=repo/"coach4/loop/loop-config-rotation3.json"
    config.parent.mkdir(parents=True)
    atomic(config,dict(dataRoot=str(root),worktree=str(repo)))
    root=root/"coach4-loop"
    root.mkdir()
    save("done")
    with patch("switch_confirm.subprocess.call",return_value=0) as launcher:
        # subprocess.check_output uses run rather than call.
        try:
            main(repo)
        except SystemExit as exit_status:
            assert exit_status.code==0
        assert git(repo,"branch","--show-current")==BRANCH
        args=launcher.call_args.args[0]
        assert args[-3:]==["-SirApproved","-Config",str(config)] and "-Once" not in args
