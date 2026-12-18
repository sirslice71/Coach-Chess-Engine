"""PGO G2 pack and exactly 20 smoke games; never launches the 1,500-game scripts."""
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time
import urllib.request
import zipfile

import chess
import chess.pgn

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / ".g2-source" / "coach3"
OUT = ROOT / "pack-output"
PACK = OUT / "coach3-mateguard-pack"
PINS = json.loads((HERE / "pins.json").read_text())
sys.path.insert(0, str(SOURCE / "scripts"))
import build_pgo as pgo

A = "Coach3-G2"
B = "Coach3-pawn-v3.0.0"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def dump(path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, indent=2) + "\n")


def fetch(url):
    req = urllib.request.Request(url, headers={"User-Agent": "Coach-pack-builder"})
    with urllib.request.urlopen(req, timeout=180) as response:
        return response.read()


def unzip(data, dest):
    dest.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        for name in archive.namelist():
            assert (dest / name).resolve().is_relative_to(dest.resolve())
        archive.extractall(dest)


def build(target, flags):
    command = ["cargo", "build", "--release", "--locked", "--no-default-features",
               "--features", PINS["candidateFeatures"], "--target-dir", str(target)]
    for name in pgo.BINS:
        command += ["--bin", name]
    subprocess.run(command, cwd=SOURCE, env={**os.environ, "RUSTFLAGS": flags}, check=True)
    return {name: target / "release" / (name + ".exe") for name in pgo.BINS}


def candidate():
    root = (ROOT / ".mateguard-pack-build").resolve()
    assert root.parent == ROOT.resolve()
    profiles = root / "profiles"
    profiles.mkdir(parents=True, exist_ok=False)
    cpu = "-C target-cpu=x86-64-v3"
    generated = build(root / "generate", "-C profile-generate=" + str(profiles) + " " + cpu)
    pgo.train(generated, PINS["pgoTrainingDepth"])
    raw = sorted(profiles.glob("*.profraw"))
    assert raw
    merged = root / "merged.profdata"
    subprocess.run([pgo.profdata_tool(), "merge", "-o", str(merged), *map(str, raw)], check=True)
    final = build(root / "use", "-C profile-use=" + str(merged) + " " + cpu)
    ordinary = build(root / "ordinary", cpu)
    parity = {}
    for name, switch in [("coach2-search-jobs.tsv", []), ("coach2-clock-jobs.tsv", ["--clock"]),
                         ("coach2-vclock-jobs.tsv", ["--vclock"])]:
        jobs = (SOURCE / "reference-inputs" / name).read_bytes()
        left = subprocess.run([str(ordinary["coach2-search-lab"]), *switch], input=jobs,
                              capture_output=True, check=True, timeout=1800).stdout
        right = subprocess.run([str(final["coach2-search-lab"]), *switch], input=jobs,
                               capture_output=True, check=True, timeout=1800).stdout
        assert left == right, name + ": PGO output differs"
        parity[name] = {"rows": len(right.splitlines()), "byteIdentical": True}
    dest = PACK / "coach3-g2-v3.exe"
    shutil.copy2(final["coach2-uci"], dest)
    record = {"source": PINS["candidateCommit"], "features": PINS["candidateFeatures"],
              "noDefaultFeatures": True, "cpu": PINS["cpu"], "pext": False,
              "rust": subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout,
              "trainingDepth": 9, "training": "37 search jobs plus 24 opening UCI searches, exactly the release helper's train function",
              "profiles": len(raw), "exeSha256": sha(dest), "pgoParity": parity}
    dump(PACK / "G2-BUILD.json", record)
    return record


def external_tools():
    tool_data = fetch(PINS["fastchess"]["url"])
    assert "sha256:" + hashlib.sha256(tool_data).hexdigest() == PINS["fastchess"]["digest"]
    tool_root = OUT / "external-fastchess"
    unzip(tool_data, tool_root)
    binaries = list(tool_root.rglob("fastchess.exe"))
    assert len(binaries) == 1
    book_data = fetch(PINS["book"]["url"])
    git_blob = hashlib.sha1(("blob %d\0" % len(book_data)).encode() + book_data).hexdigest()
    assert git_blob == PINS["book"]["gitBlobSha1"]
    book_root = OUT / "external-book"
    unzip(book_data, book_root)
    books = list(book_root.rglob("8moves_v3.pgn"))
    assert len(books) == 1
    return binaries[0].resolve(), books[0].resolve()


def smoke(fastchess, book):
    assert PINS["smoke"]["games"] == 20
    smoke_dir = OUT / "smoke"
    smoke_dir.mkdir()
    argv = [str(fastchess),
            "-engine", "cmd=" + str((PACK / "coach3-g2-v3.exe").resolve()), "name=" + A,
            "-engine", "cmd=" + str((PACK / "coach3-pawn-v3.0.0.exe").resolve()), "name=" + B,
            "-each", "proto=uci", "tc=10+0.1", "option.Hash=16", "option.OpeningVariety=false",
            "option.TimeManagerV2=false", "-openings", "file=" + str(book), "format=pgn", "order=random",
            "-srand", str(PINS["smoke"]["openingSeed"]), "-games", "2", "-repeat", "-rounds", "10",
            "-concurrency", "4", "-ratinginterval", "2", "-output", "format=fastchess", "-report", "penta=true",
            "-pgnout", "file=games.pgn", "-log", "file=engine.log", "level=trace", "engine=true", "compress=false"]
    dump(smoke_dir / "command.json", argv)
    start = time.perf_counter()
    done = subprocess.run(argv, cwd=smoke_dir, capture_output=True, text=True, timeout=1800)
    seconds = time.perf_counter() - start
    output = done.stdout + "\n" + done.stderr
    (smoke_dir / "match.log").write_text(output)
    print(output, flush=True)
    assert done.returncode == 0, done.returncode
    games = []
    with (smoke_dir / "games.pgn").open(encoding="utf-8-sig") as handle:
        while (game := chess.pgn.read_game(handle)) is not None:
            assert not game.errors
            games.append(game)
    assert len(games) == 20
    wdl = {"wins": 0, "draws": 0, "losses": 0}
    starts = {}
    failures = []
    for game in games:
        white, black = game.headers["White"], game.headers["Black"]
        assert {white, black} == {A, B}
        result = game.headers["Result"]
        assert result in ["1-0", "0-1", "1/2-1/2"]
        headers = " ".join(game.headers.values())
        if re.search(r"time forfeit|time loss|loses on time|lost on time|disconnect|crash|illegal|stalled", headers, re.I):
            failures.append(dict(game.headers))
        board = game.board()
        opening = []
        for i, move in enumerate(game.mainline_moves()):
            assert move in board.legal_moves
            if i < 16:
                opening.append(move.uci())
            board.push(move)
        assert len(opening) == 16
        starts.setdefault(tuple(opening), []).append(white)
        outcome = "draws" if result == "1/2-1/2" else "wins" if (result == "1-0") == (white == A) else "losses"
        wdl[outcome] += 1
    assert len(starts) == 10 and all(sorted(v) == sorted([A, B]) for v in starts.values())
    assert not failures, failures
    vectors = re.findall(r"Ptnml\(0-2\):\s*\[([0-9,\s]+)\]", output)
    assert vectors, "No pentanomial report"
    penta = [int(v) for v in vectors[-1].split(",")]
    assert len(penta) == 5 and sum(penta) == 10
    assert abs(sum(i * .5 * n for i, n in enumerate(penta)) - (wdl["wins"] + .5 * wdl["draws"])) < .01
    assert not re.search(r"loses on time|lost on time|engine crashed|engine disconnected|illegal move|stalled connection", output, re.I)
    score = re.findall(r"Games:\s*(\d+),.*?Points:\s*([\d.]+)\s*\(([\d.]+)\s*%\)", output)
    assert score and int(score[-1][0]) == 20, "Pack score parser does not match actual fastchess output"
    assert abs(float(score[-1][1]) - (wdl["wins"] + .5 * wdl["draws"])) < .01
    result = {"games": 20, "tc": "10+0.1", "concurrency": 4, "hashMB": 16, "candidate": A, "baseline": B,
              "candidateWDL": wdl, "candidateScorePercent": 100 * (wdl["wins"] + .5 * wdl["draws"]) / 20,
              "pairedStarts": 10, "pentanomial": penta, "timeLosses": 0, "crashes": 0, "illegalMoves": 0, "seconds": seconds,
              "fastchessSha256": sha(fastchess), "bookSha256": sha(book),
              "pentanomialLines": [line for line in output.splitlines() if re.search("Ptnml|pentanomial", line, re.I)],
              "interpretation": "Startup/completion smoke only, not a 1,500-game result or strength acceptance."}
    dump(smoke_dir / "summary.json", result)
    print("MATEGUARD_SMOKE " + json.dumps(result), flush=True)
    return result


def main():
    PACK.mkdir(parents=True)
    assert subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT / ".g2-source",
                          capture_output=True, text=True, check=True).stdout.strip() == PINS["candidateCommit"]
    g2 = candidate()
    baseline = fetch(PINS["releaseExeUrl"])
    assert hashlib.sha256(baseline).hexdigest() == PINS["releaseExeSha256"]
    (PACK / "coach3-pawn-v3.0.0.exe").write_bytes(baseline)
    for name in ["run_mateguard_pack.ps1", "RUN_MATEGUARD_PACK_10s.cmd", "RUN_MATEGUARD_PACK_60s.cmd"]:
        shutil.copy2(HERE / name, PACK / name)
    for path in [PACK / "coach3-g2-v3.exe", PACK / "coach3-pawn-v3.0.0.exe"]:
        result = subprocess.run([str(path)], input="uci\nquit\n", text=True, capture_output=True, timeout=30, check=True)
        assert "3.0.0" in result.stdout and "uciok" in result.stdout
    fastchess, book = external_tools()
    checked = smoke(fastchess, book)
    for name in ["LICENSE"]:
        shutil.copy2(ROOT / ".g2-source" / name, PACK / name)
    shutil.copy2(HERE / "COZY-CHESS-LICENSE.txt", PACK / "COZY-CHESS-LICENSE.txt")
    manifest = {"candidate": g2, "control": {"source": PINS["controlCommit"], "features": PINS["controlFeatures"],
                "cpu": "x86-64-v3", "pgo": True, "exeSha256": PINS["releaseExeSha256"], "exactPublishedRelease": True},
                "smoke": checked, "packWorkflowSource": subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT,
                text=True, capture_output=True, check=True).stdout.strip()}
    dump(PACK / "MANIFEST.json", manifest)
    hours = checked["seconds"] * 75 / 3600
    readme = f"""# Coach 3 G2 Mate-Guard Pack

A: coach3-g2-v3.exe --no-default-features --features corrhist-mateguard-medium
   Source {PINS['candidateCommit']}; G2 skips pawn correction when |raw| >=1500 cp or total non-pawn material <=1500 cp.
B: coach3-pawn-v3.0.0.exe -- the exact published v3.0.0 executable, source {PINS['controlCommit']}, pawn correction.
Both are Rust 1.100.1 PGO x86-64-v3 builds (AVX2-class CPU required), training depth 9, no PEXT.
SHA-256 and build provenance: MANIFEST.json and G2-BUILD.json.

Extract the included coach3-mateguard-pack.zip into its own folder.
Double-click RUN_MATEGUARD_PACK_10s.cmd (10+0.1), then RUN_MATEGUARD_PACK_60s.cmd (60+0.6).
Both use concurrency 4, Hash16, OpeningVariety=false, TimeManagerV2=false and 750 paired starts (1,500 games).
The helper reuses your existing fastchess.exe and 8moves_v3.pgn, like earlier Coach packs;
it searches the pack/nearby folders, Desktop, Downloads and Documents, or asks for their paths.
CI used fastchess {PINS['fastchessTag']} and the pinned official-stockfish/books 8moves_v3.
Those external tools/data are not redistributed inside this pack.
A two-game clock check precedes the real match and waits for Enter. CI did NOT launch either 1,500-game match.

Planning time at concurrency 4: roughly 2-4 hours at 10+0.1 and 12-24 hours at 60+0.6.
The 20-game CI smoke took {checked['seconds']:.1f}s; a simple 1,500-game extrapolation is {hours:.2f}h
at 10+0.1 or roughly {hours*6:.2f}h at 60+0.6. Allow extra time; PC speed and game lengths vary.

fastchess output includes pentanomial statistics. games.pgn, match.log and SUMMARY.txt go under matches/.
Running the same launcher again resumes an unfinished run. Choose N to archive an old run for a fresh retest.
Pass rule: OVER 50% PASS; 48-50% NEAR MISS with ONE retest; UNDER 48% REJECT.
This is an experiment, not a cleared 3.1 strength improvement; earlier diagnostics still left one mating-PV delay.

CI smoke only: {checked['candidateWDL']} for A, {checked['candidateScorePercent']:.1f}%;
20 games, 10 paired starts, no crashes, time losses or illegal moves. Do not treat this small sample as acceptance.
"""
    (PACK / "README.md").write_text(readme)
    archive = OUT / "coach3-mateguard-pack.zip"
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for file in PACK.iterdir():
            zf.write(file, file.name)
    print("MATEGUARD_PACK " + json.dumps({"zip": archive.name, "sha256": sha(archive),
          "candidateSha256": g2["exeSha256"], "controlSha256": PINS["releaseExeSha256"]}), flush=True)


if __name__ == "__main__":
    main()
