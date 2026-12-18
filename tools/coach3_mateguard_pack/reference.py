"""Independent end-e10 reference; no Coach or match is started."""
import hashlib
import json
from pathlib import Path
import tarfile
import urllib.request
from urllib.parse import urlencode

import chess
import chess.engine

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "pack-reference"
PINS = json.loads((HERE / "pins.json").read_text())


def fetch(url):
    req = urllib.request.Request(url, headers={"User-Agent": "Coach-release-diagnostic"})
    with urllib.request.urlopen(req, timeout=180) as response:
        return response.read()


def main():
    OUT.mkdir(exist_ok=True)
    release = json.loads(fetch("https://api.github.com/repos/official-stockfish/Stockfish/releases/latest"))
    assert release["tag_name"] == PINS["stockfishTag"] and not release["prerelease"]
    archive = fetch(PINS["stockfish"]["url"])
    assert "sha256:" + hashlib.sha256(archive).hexdigest() == PINS["stockfish"]["digest"]
    tar = OUT / "stockfish.tar.gz"
    tar.write_bytes(archive)
    unpacked = OUT / "stockfish"
    with tarfile.open(tar) as tf:
        tf.extractall(unpacked, filter="data")
    candidates = [p for p in unpacked.rglob("stockfish-linux-x86-64-universal") if p.is_file()]
    assert len(candidates) == 1, candidates
    exe = candidates[0]
    exe.chmod(0o755)
    fields = next(l.split("\t") for l in (ROOT / ".g2-source/coach3/reference-inputs/coach2-search-jobs.tsv").read_text().splitlines()
                  if l.startswith("end-e10\t"))
    fen = fields[1]
    board = chess.Board(fen)
    assert board.is_valid()
    pieces = len(board.piece_map())
    tablebase = {"pieces": pieces, "limit": 7, "eligible": pieces <= 7, "lookedUp": False}
    if pieces <= 7:
        url = "https://tablebase.lichess.ovh/standard?" + urlencode({"fen": fen})
        tablebase.update({"lookedUp": True, "url": url, "response": json.loads(fetch(url))})
    else:
        tablebase["reason"] = "Position has %d pieces, above the requested 7-piece limit; no query sent." % pieces
    engine = chess.engine.SimpleEngine.popen_uci(str(exe))
    engine_id = dict(engine.id)
    engine.configure({"Threads": 1, "Hash": 64, "SyzygyPath": ""})
    engine.configure({"Clear Hash": None})
    info = engine.analyse(board, chess.engine.Limit(depth=30))
    engine.quit()
    assert info["depth"] >= 30
    pv = [m.uci() for m in info["pv"]]
    replay = board.copy()
    for move in pv:
        replay.push_uci(move)
    score = info["score"].white()
    cp, mate = score.score(), score.mate()
    if cp is None:
        comparison = {"closest": None, "plainWords": "Stockfish finds forced mate, so neither finite centipawn number has a meaningful numerical distance to it. G2 describes a more severe loss, but this is not a numerical closeness verdict."}
    else:
        gaps = {"pawn": abs(cp - (-2129)), "g2": abs(cp - (-2716))}
        closest = "tie" if gaps["pawn"] == gaps["g2"] else min(gaps, key=gaps.get)
        comparison = {"closest": closest, "absoluteCpGaps": gaps,
                      "plainWords": ("Pawn-only" if closest == "pawn" else "G2" if closest == "g2" else "Both equally") +
                      " is closer to Stockfish's printed White-relative centipawn score. This compares displayed scores, not calibrated engine strength."}
    result = {"candidateSource": PINS["candidateCommit"], "fen": fen, "pieces": pieces,
              "stockfishRelease": release["tag_name"], "stockfish": engine_id,
              "archiveSha256": hashlib.sha256(archive).hexdigest(),
              "exeSha256": hashlib.sha256(exe.read_bytes()).hexdigest(),
              "threads": 1, "hashMB": 64, "syzygyPath": "", "depth": info["depth"],
              "scoreWhiteCp": cp, "mateWhite": mate, "nodes": info.get("nodes"),
              "pvUci": pv, "pvSan": board.variation_san(info["pv"]),
              "pvTerminalFen": replay.fen(), "pvEndsInMate": replay.is_checkmate(),
              "tablebase": tablebase, "coachScoresWhiteCp": {"pawn": -2129, "g2": -2716},
              "comparison": comparison}
    (OUT / "end-e10.json").write_text(json.dumps(result, indent=2) + "\n")
    print("END_E10_REFERENCE " + json.dumps(result), flush=True)


if __name__ == "__main__":
    main()
