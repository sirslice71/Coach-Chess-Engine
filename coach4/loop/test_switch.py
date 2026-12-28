"""Windows CI: no checkout or live launcher involved."""
from pathlib import Path
from tempfile import TemporaryDirectory
import threading
import time

from controller import atomic, digest, lock, Loop
from switch_confirm import at_boundary

with TemporaryDirectory() as tmp:
    root = Path(tmp)
    config = root/"rotation.json"
    config.write_text("{}")
    def save(stage, failures=0):
        row=dict(stage=stage,sequence=1,failures=failures,config=digest(config),
                 errors=["selfplay: Teacher must report id name Stockfish 19"])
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
