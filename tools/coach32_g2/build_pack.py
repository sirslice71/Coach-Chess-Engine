"""Build RC+G2 and pinned RC PGO pack; launch exactly 20 smoke games only."""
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
OUT = ROOT / "g32-pack-output"
PACK = OUT / "coach32-g2-pack"
PINS = json.loads((HERE / "pins.json").read_text())
A = "Coach3.2-G2-on-RC"
B = "Coach3.1-RC"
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



def build_variant(label, source, guarded=False):
    target = (ROOT / ".g32-pack-build" / label).resolve()
    env = {**os.environ, "CARGO_TARGET_DIR": str(target), "RUSTFLAGS": ""}
    command = [sys.executable, "scripts/build_pgo.py", "--cpu", "x86-64-v3"]
    if guarded:
        command.append("--mateguard-medium")
    subprocess.run(command, cwd=source, env=env, check=True)
    stem = "pgo-g2-medium" if guarded else "pgo-corrhist"
    record = json.loads((target / (stem + "-build.json")).read_text())
    expected = "coach3-corrhist,coach3-king-safety" + (",corrhist-mateguard-medium" if guarded else "")
    assert record["features"] == expected and record["cpu"] == "x86-64-v3" and record["pext"] is False
    binaries = {name: Path(item["path"]) for name, item in record["binaries"].items()}
    for name, item in record["binaries"].items():
        assert sha(binaries[name]) == item["sha256"]
    ordinary = target / "ordinary"
    args = ["cargo", "build", "--release", "--locked", "--bin", "coach2-search-lab",
            "--target-dir", str(ordinary)]
    if guarded:
        args += ["--features", "corrhist-mateguard-medium"]
    subprocess.run(args, cwd=source, env={**env, "RUSTFLAGS": "-C target-cpu=x86-64-v3"}, check=True)
    parity = []
    for name, switch in [("coach2-search-jobs.tsv", []), ("coach2-clock-jobs.tsv", ["--clock"]),
                         ("coach2-vclock-jobs.tsv", ["--vclock"])]:
        data = (source / "reference-inputs" / name).read_bytes()
        before = subprocess.run([str(ordinary / "release/coach2-search-lab.exe"), *switch], input=data,
                                capture_output=True, check=True, timeout=1800).stdout
        after = subprocess.run([str(binaries["coach2-search-lab"]), *switch], input=data,
                               capture_output=True, check=True, timeout=1800).stdout
        assert before == after, (label, name, "PGO differs from ordinary")
        parity.append({"pack": name, "rows": len(after.splitlines()), "byteIdentical": True,
                       "outputSha256": hashlib.sha256(after).hexdigest()})
    record.update({"source": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=source, text=True).strip(),
                   "label": label, "pgoParity": parity})
    dump(OUT / (label + "-BUILD.json"), record)
    return binaries, record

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
            "-engine", "cmd=" + str((PACK / "coach32-g2-v3.exe").resolve()), "name=" + A,
            "-engine", "cmd=" + str((PACK / "coach31-rc-v3.exe").resolve()), "name=" + B,
            "-each", "proto=uci", "tc=10+0.1", "option.Hash=16", "option.OpeningVariety=false",
            "option.TimeManagerV2=false", "option.KingSafety=true", "-openings", "file=" + str(book), "format=pgn", "order=random",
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
    print("G32_SMOKE " + json.dumps(result), flush=True)
    return result



def main():
    PACK.mkdir(parents=True)
    rc_source = ROOT / ".rc-base" / "coach3"
    assert subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=rc_source, text=True).strip() == PINS["rcBase"]
    candidate, candidate_record = build_variant("candidate", ROOT / "coach3", True)
    control, control_record = build_variant("control", rc_source)
    disabled, disabled_record = build_variant("disabled-check-only", ROOT / "coach3")
    disabled_parity = []
    for name, switch in [("coach2-search-jobs.tsv", []), ("coach2-clock-jobs.tsv", ["--clock"]),
                         ("coach2-vclock-jobs.tsv", ["--vclock"])]:
        payload = (rc_source / "reference-inputs" / name).read_bytes()
        left = subprocess.run([str(control["coach2-search-lab"]), *switch], input=payload,
                              capture_output=True, check=True, timeout=1800).stdout
        right = subprocess.run([str(disabled["coach2-search-lab"]), *switch], input=payload,
                               capture_output=True, check=True, timeout=1800).stdout
        assert left == right, ("disabled PGO parity", name)
        disabled_parity.append({"pack": name, "rows": len(right.splitlines()), "byteIdentical": True,
                                "outputSha256": hashlib.sha256(right).hexdigest()})
    shutil.copy2(candidate["coach2-uci"], PACK / "coach32-g2-v3.exe")
    shutil.copy2(control["coach2-uci"], PACK / "coach31-rc-v3.exe")
    for name in ["run_g32_pack.ps1", "RUN_G32_G2_PACK_10s.cmd", "RUN_G32_G2_PACK_60s.cmd"]:
        shutil.copy2(HERE / name, PACK / name)
    for name in ["LICENSE", "COZY-CHESS-LICENSE.txt"]:
        shutil.copy2(HERE / name, PACK / name)
    fastchess, book = external_tools()
    checked = smoke(fastchess, book)
    for label, record in [("candidate", candidate_record), ("control", control_record)]:
        dump(PACK / (label.upper() + "-BUILD.json"), record)
    manifest = {"rcBase": PINS["rcBase"], "originalGuardSource": PINS["originalGuardSource"],
                "packSource": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
                "candidate": {"file": "coach32-g2-v3.exe", "sha256": sha(PACK / "coach32-g2-v3.exe"),
                              "build": candidate_record},
                "control": {"file": "coach31-rc-v3.exe", "sha256": sha(PACK / "coach31-rc-v3.exe"),
                            "build": control_record}, "disabledPgoParity": disabled_parity,
                "smoke": checked, "realMatch": PINS["local"],
                "status": "HOLD: Sir must confirm KS 60+0.6 PASS before either real match"}
    dump(PACK / "MANIFEST.json", manifest)
    readme = f"""# Coach 3.2 G2 on the frozen 3.1 RC - HOLD

Do not run a real match unless Sir's KS 60+0.6 pack PASSES. The runner asks for KS60PASS confirmation.

A: coach32-g2-v3.exe, RC king safety + pawn correction + opt-in corrhist-mateguard-medium.
B: coach31-rc-v3.exe, unmodified frozen RC {PINS['rcBase']}, default king safety + pawn correction.
Both: Rust 1.100.1 PGO x86-64-v3, no PEXT, training depth 9. KingSafety=true, TimeManagerV2=false,
OpeningVariety=false and Hash16 during matches; one search thread per engine.
No NPH or other guard presets. G2 skips APPLYING pawn correction when abs(raw)>=1500 cp or
both sides' non-pawn material<=1500 cp (N300/B310/R500/Q900); learning is unchanged.
The raw evaluation includes RC king safety. Engine version identity remains the RC's base 3.0.0;
this pack is distinguished by file labels, source commits and SHA-256, not a release/version promotion.

Double-click RUN_G32_G2_PACK_10s.cmd (10+0.1), then RUN_G32_G2_PACK_60s.cmd (60+0.6), only after KS passes.
Each is 750 paired starts / 1500 games, concurrency 18 (same as KS pack), fastchess, random 8moves_v3.
The helper locates your existing fastchess.exe/book; they are not redistributed.
Clock check and Enter confirmation precede the full match; resume support and pentanomial reports are retained.
Pass >50%; 48-50% near miss with ONE retest; <48% reject. Candidate A's perspective.

CI ran exactly 20 games at 10+0.1, concurrency 4: {checked['candidateWDL']},
score {checked['candidateScorePercent']:.1f}%, zero time losses/crashes/illegal moves.
This is only startup/completion smoke, not strength acceptance. No real 1500-game run was started.
Smoke took {checked['seconds']:.1f}s. A descriptive 1500-game extrapolation at concurrency18 is
{checked['seconds']*75*4/18/3600:.2f}h at 10+0.1, about six times that at 60+0.6.
Plan extra time for CPU differences and game length; approximately 30-90 minutes / 3-9 hours is a rough guide.

Full provenance: MANIFEST.json and candidate/control BUILD.json. The feature-disabled PGO build is
test-only and is not included as a third playing engine. This branch does not modify or release the RC.
"""
    (PACK / "README.md").write_text(readme)
    archive = OUT / "coach32-g2-pack.zip"
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as out:
        for file in PACK.iterdir():
            out.write(file, file.name)
    print("G32_PACK " + json.dumps({"file": archive.name, "sha256": sha(archive),
          "candidateSha256": manifest["candidate"]["sha256"], "controlSha256": manifest["control"]["sha256"],
          "disabledPgoParity": disabled_parity, "smoke": checked}), flush=True)

if __name__ == "__main__":
    main()
