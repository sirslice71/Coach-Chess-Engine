"""Exercise the real check downloader and UCI parser on hosted Windows only."""
import tempfile
from pathlib import Path
from run import prepare, WEIGHTS
from teacher import team
from speed import backends

with tempfile.TemporaryDirectory() as tmp:
    tools = Path(tmp)/"verified"
    prepare(tools)
    print("Validated",backends(tools/"lc0.exe"))
    with team([str(tools/"lc0.exe")],tools/WEIGHTS,1,"trivial") as score:
        for n in (1,25,50,100):
            print("PROTOCOL",n,score(["rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                                    "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"],n))
