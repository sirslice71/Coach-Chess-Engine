"""Real publisher UCI parser with the built-in trivial evaluator, no games."""
from pathlib import Path
import sys
from teacher import team
with team([str(Path(sys.argv[1]).resolve())], Path("weights.gz").resolve(), 1, "trivial") as score:
    for n in (1,100):
        print("PROTOCOL",n,score(["rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"],n))
