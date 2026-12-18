"""Build versioned 3.1.0 artifact and prove it still plays exactly like frozen RC. Never publishes."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib
import zipfile
import chess
import chess.engine

ROOT = Path.cwd()
SRC = ROOT / "coach3"
BASE = ROOT / ".rc-base" / "coach3"
OUT = ROOT / "release-prep-output"
BUNDLE = OUT / "coach31-release-ready"
BUNDLE.mkdir(parents=True, exist_ok=True)

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def build(source, label):
    target = (ROOT / ".release31-build" / label).resolve()
    subprocess.run([sys.executable, "scripts/build_pgo.py", "--cpu", "x86-64-v3"], cwd=source,
                   env={**os.environ, "CARGO_TARGET_DIR": str(target), "RUSTFLAGS": ""}, check=True)
    record = json.loads((target / "pgo-corrhist-build.json").read_text())
    assert record["cpu"] == "x86-64-v3" and record["pext"] is False
    assert record["features"] == "coach3-corrhist,coach3-king-safety"
    exe = Path(record["binaries"]["coach2-uci"]["path"])
    assert sha(exe) == record["binaries"]["coach2-uci"]["sha256"]
    return exe, record

def main():
    package = tomllib.loads((SRC / "Cargo.toml").read_text())
    assert package["package"]["version"] == "3.1.0"
    assert package["features"]["default"] == ["coach3-corrhist", "coach3-king-safety"]
    assert not any("mateguard" in key or "nonpawn" in key for key in package["features"])
    assert subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=BASE, text=True).strip() == "dca6839392a6521b7975cacc4c9b3629dd5a624d"
    exe, record = build(SRC, "versioned")
    control, control_record = build(BASE, "rc")
    cases = []
    for line in (SRC / "reference-inputs/coach2-search-jobs.tsv").read_text().splitlines():
        if line.strip():
            ident, fen, moves, depth = line.split("\t")
            board = chess.Board() if fen == "startpos" else chess.Board(fen)
            for move in moves.split():
                board.push_uci(move)
            cases.append((ident, board))
    for item in json.loads((SRC / "reference-inputs/coach31-sts20.json").read_text())["positions"]:
        board, ops = chess.Board.from_epd(item["epd"])
        cases.append((ops["id"], board))
    assert len(cases) == 57
    answers = {}
    for name, binary, identity in [("versioned", exe, "Coach3 3.1.0 (Coach2 port)"),
                                   ("rc", control, "Coach3 3.0.0 (Coach2 port)")]:
        rows = []
        with chess.engine.SimpleEngine.popen_uci(str(binary.resolve()), timeout=600) as engine:
            assert engine.id["name"] == identity
            assert engine.options["KingSafety"].default is True
            assert engine.options["TimeManagerV2"].default is False
            assert engine.options["OpeningVariety"].default is True
            engine.configure({"Hash": 16, "OpeningVariety": False})
            for ident, board in cases:
                result = engine.play(board, chess.engine.Limit(depth=10), game=object(), info=chess.engine.INFO_ALL)
                assert result.move in board.legal_moves
                score = result.info["score"].pov(board.turn)
                replay = board.copy()
                for move in result.info.get("pv", []):
                    assert move in replay.legal_moves
                    replay.push(move)
                row = {"id": ident, "fen": board.fen(), "depth": result.info["depth"],
                       "bestmove": result.move.uci(), "nodes": result.info["nodes"],
                       "scoreCp": score.score(), "scoreMate": score.mate(),
                       "pv": [move.uci() for move in result.info.get("pv", [])]}
                rows.append(row)
        answers[name] = rows
        (OUT / (name + "-57.jsonl")).write_text("".join(json.dumps(row) + "\n" for row in rows))
    assert answers["versioned"] == answers["rc"], "Version-only PGO playing output differs"
    shutil.copy2(exe, BUNDLE / "Coach-3.1.0.exe")
    shutil.copy2(SRC / "Coach-3.1.0-release-notes.md", BUNDLE / "Coach-3.1.0-release-notes.md")
    shutil.copy2(ROOT / "tools/coach31_release/publish.py", BUNDLE / "publish.py")
    shutil.copy2(ROOT / "LICENSE", BUNDLE / "LICENSE")
    shutil.copy2(ROOT / "tools/coach31_release/COZY-CHESS-LICENSE.txt", BUNDLE / "COZY-CHESS-LICENSE.txt")
    source = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    manifest = {"repository": "sirslice71/Coach-Chess-Engine", "version": "3.1.0", "baseRC": "dca6839392a6521b7975cacc4c9b3629dd5a624d",
                "sourceCommit": source, "workflowRun": int(os.environ["GITHUB_RUN_ID"]),
                "exeSha256": sha(BUNDLE / "Coach-3.1.0.exe"),
                "notesSha256": sha(BUNDLE / "Coach-3.1.0-release-notes.md"),
                "licenseFiles": {name: sha(BUNDLE / name) for name in ["LICENSE", "COZY-CHESS-LICENSE.txt"]},
                "pgo": record, "controlPgo": control_record, "parityPositions": 57, "differences": 0,
                "status": "HOLD until KS60 PASS and Sir explicitly authorizes tagging; no tag/release created"}
    (BUNDLE / "MANIFEST.json").write_text(json.dumps(manifest, indent=2) + "\n")
    (BUNDLE / "README.md").write_text(
        "# Coach 3.1.0 release-ready artifact - NOT PUBLISHED\n\n"
        "Built source: " + source + "\n"
        "Workflow: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/" + str(manifest["workflowRun"]) + "\n"
        "SHA-256: " + manifest["exeSha256"] + "\n\n"
        "Do not publish until Sir's KS 60+0.6 result PASSES and Sir says to tag.\n"
        "Keep all files together. On Windows with Python and authenticated gh, one FUTURE command is:\n"
        "python publish.py --wins W --draws D --losses L --score S --elo \"E +/- M\" --publish --sir-approved\n"
        "Replace W/D/L/S/E/M with the actual KS60 result; synthetic self-test data are not evidence.\n"
        "Omit --publish to preview only. --check verifies artifact/UCI only. No script is run automatically.\n"
        "The publisher checks exact green CI, unchanged branch head, hashes, UCI version, 1500 games,\n"
        ">50% and a consistent score, then creates annotated v3.1.0 and the release with the PGO exe.\n"
        "It never changes a branch, moves a tag or overwrites a release.\n"
    )
    subprocess.run([sys.executable, str(BUNDLE / "publish.py"), "--check"], check=True)
    archive = OUT / "coach31-release-ready.zip"
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as z:
        for file in BUNDLE.iterdir():
            z.write(file, file.name)
    print("RELEASE_PREP_READY " + json.dumps({**manifest, "zipSha256": sha(archive)}), flush=True)

if __name__ == "__main__":
    main()
