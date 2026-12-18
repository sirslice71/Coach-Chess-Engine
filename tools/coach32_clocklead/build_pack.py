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
OUT = ROOT / "clocklead-pack-output"
PACK = OUT / "coach32-clocklead-pack"
PINS = json.loads((HERE / "pins.json").read_text())
A = "Coach3.2-ClockLead"
B = "Coach3.1.0"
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



def build_variant(label, source):
    target = (ROOT / ".g32-pack-build" / label).resolve()
    env = {**os.environ, "CARGO_TARGET_DIR": str(target), "RUSTFLAGS": ""}
    command = [sys.executable, "scripts/build_pgo.py", "--cpu", "x86-64-v3"]
    subprocess.run(command, cwd=source, env=env, check=True)
    stem = "pgo-corrhist"
    record = json.loads((target / (stem + "-build.json")).read_text())
    expected = "coach3-corrhist,coach3-king-safety"
    assert record["features"] == expected and record["cpu"] == "x86-64-v3" and record["pext"] is False
    binaries = {name: Path(item["path"]) for name, item in record["binaries"].items()}
    for name, item in record["binaries"].items():
        assert sha(binaries[name]) == item["sha256"]
    ordinary = target / "ordinary"
    args = ["cargo", "build", "--release", "--locked", "--bin", "coach2-search-lab",
            "--target-dir", str(ordinary)]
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


def smoke(fastchess, book, tc):
    assert PINS["smoke"]["games"] == 20
    smoke_dir = OUT / ("smoke-" + tc.replace("+","p").replace(".",""))
    smoke_dir.mkdir()
    argv = [str(fastchess),
            "-engine", "cmd=" + str((PACK / "coach32-clocklead-v3.exe").resolve()), "name=" + A, "option.ClockLeadExtension=true",
            "-engine", "cmd=" + str((PACK / "Coach-3.1.0.exe").resolve()), "name=" + B,
            "-each", "proto=uci", "tc=" + tc, "option.Hash=16", "option.OpeningVariety=false",
            "option.TimeManagerV2=false", "option.KingSafety=true", "option.Telemetry=true", "-openings", "file=" + str(book), "format=pgn", "order=random",
            "-srand", str(PINS["smoke"]["openingSeed"]), "-games", "2", "-repeat", "-rounds", "10",
            "-concurrency", "4", "-ratinginterval", "2", "-output", "format=fastchess", "-report", "penta=true",
            "-pgnout", "file=games.pgn", "-log", "file=engine.log", "level=trace", "engine=true", "compress=false"]
    dump(smoke_dir / "command.json", argv)
    start = time.perf_counter()
    done = subprocess.run(argv, cwd=smoke_dir, capture_output=True, text=True, timeout=3600)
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
    pgn_clocks = []
    failures = []
    for game in games:
        white, black = game.headers["White"], game.headers["Black"]
        assert {white, black} == {A, B}
        result = game.headers["Result"]
        assert result in ["1-0", "0-1", "1/2-1/2"]
        for node in game.mainline():
            if node.clock() is not None: pgn_clocks.append(node.clock())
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
    result = {"games": 20, "tc": tc, "concurrency": 4, "hashMB": 16, "candidate": A, "baseline": B,
              "candidateWDL": wdl, "candidateScorePercent": 100 * (wdl["wins"] + .5 * wdl["draws"]) / 20,
              "pairedStarts": 10, "pentanomial": penta, "timeLosses": 0, "crashes": 0, "illegalMoves": 0, "seconds": seconds,
              "fastchessSha256": sha(fastchess), "bookSha256": sha(book),
              "pentanomialLines": [line for line in output.splitlines() if re.search("Ptnml|pentanomial", line, re.I)],
              "interpretation": "Startup/completion smoke only, not a 1,500-game result or strength acceptance."}
    dump(smoke_dir / "summary.json", result)
    result["lowestPgnClockSecondsEitherSide"] = min(pgn_clocks) if pgn_clocks else None
    result["clockTelemetry"] = clock_metrics(smoke_dir / "engine.log")
    dump(smoke_dir / "summary.json", result)
    print("CLOCKLEAD_SMOKE " + json.dumps(result), flush=True)
    return result



def clock_metrics(path):
    text=path.read_text(encoding="utf-8-sig",errors="replace")
    # Preserve the exact logger format to make every classification auditable.
    lines=text.splitlines()
    print("CLOCK_LOG_SAMPLE "+json.dumps(lines[:12]+[l for l in lines if "info string time mode" in l][:4]),flush=True)
    clocks=[int(x) for l in lines if "go wtime " in l for x in re.findall(r"(?:wtime|btime) (\d+)",l)]
    out={"lowestObservedGoClockMsEitherSide":min(clocks) if clocks else None,"preMoveClockObservations":len(clocks),
         "clockDefinition":"Minimum of all wtime/btime values in sent go commands, before each move; not an inferred post-move clock."}
    timing=[]
    for line in lines:
        match=re.search(r"info string time mode clock alloc (\d+) soft (\d+) elapsed (\d+) depth .*? stop (\S+) .*? fullmove (\d+)",line)
        if match and int(match[2])>0:
            label="candidate" if A in line else "baseline" if B in line else "unclassified"
            timing.append({"engine":label,"alloc":int(match[1]),"soft":int(match[2]),"elapsed":int(match[3]),"stop":match[4],"fullmove":int(match[5])})
    out["timingRows"]=len(timing)
    out["elapsedOverInitialSoftMean"]=sum(r["elapsed"]/r["soft"] for r in timing)/len(timing) if timing else None
    out["initialSoftDefinition"]="Telemetry reports initial soft=0.55*(alloc-5); not the later stability-adjusted deadline."
    out["classifiedRows"]={n:sum(r["engine"]==n for r in timing) for n in ["candidate","baseline","unclassified"]}
    out["baselineElapsedOverInitialSoftMean"]=(sum(r["elapsed"]/r["soft"] for r in timing if r["engine"]=="baseline")/
        sum(r["engine"]=="baseline" for r in timing)) if any(r["engine"]=="baseline" for r in timing) else None
    ext=[int(n) for n in re.findall(r"info string clocklead extensions (\d+)",text)]
    out["candidateMovesWithExtension"]=sum(n>0 for n in ext)
    out["extensionIterations"]=sum(ext)
    dump(path.parent/"clock-metrics.json",{"summary":out,"timing":timing})
    assert clocks,"No clock commands found in smoke log"
    assert timing,"No timing telemetry captured"
    return out

def compare_release(candidate):
    # PGO ordinary equality already checked by build_variant; direct official control check too.
    cases=[]
    for line in (ROOT/"coach3/reference-inputs/coach2-search-jobs.tsv").read_text().splitlines():
        if line.strip():
            ident,fen,moves,d=line.split("\t");cases.append((ident,fen,moves,d))
    for item in json.loads((ROOT/"coach3/reference-inputs/coach31-sts20.json").read_text())["positions"]:
        board,ops=chess.Board.from_epd(item["epd"]);cases.append((ops["id"],board.fen(),"","10"))
    command=["uci","setoption name Hash value 16","setoption name OpeningVariety value false"]
    for ident,fen,moves,depth in cases:
        position="position "+("startpos" if fen=="startpos" else "fen "+fen)
        if moves:position+=" moves "+moves
        command+=["ucinewgame",position,"go depth 10"]
    payload=("\n".join(command+["quit"])+"\n").encode()
    left=subprocess.run([str((PACK/"Coach-3.1.0.exe").resolve())],input=payload,capture_output=True,check=True,timeout=1800).stdout
    right=subprocess.run([str(candidate["coach2-uci"])],input=payload,capture_output=True,check=True,timeout=1800).stdout
    option=b"option name ClockLeadExtension type check default false\r\n"
    if option not in right:option=option.replace(b"\r\n",b"\n")
    assert right.count(option)==1 and option not in left
    assert right.replace(option,b"")==left,"Candidate OFF PGO differs from official3.1.0"
    assert left.count(b"bestmove ")==57
    return {"rows":57,"allSearchOutputByteIdentical":True,"onlyProtocolAddition":"ClockLeadExtension defaultfalse"}

def main():
    PACK.mkdir(parents=True)
    candidate,record=build_variant("candidate",ROOT/"coach3")
    shutil.copy2(candidate["coach2-uci"],PACK/"coach32-clocklead-v3.exe")
    release=fetch("https://github.com/sirslice71/Coach-Chess-Engine/releases/download/v3.1.0/Coach-3.1.0.exe")
    assert hashlib.sha256(release).hexdigest()=="9eb1da2811f8ffdd76062dda9cc55898f1ffb4628049fe404623525b17090f5b"
    (PACK/"Coach-3.1.0.exe").write_bytes(release)
    proof=compare_release(candidate);dump(OUT/"pgo-off-proof.json",proof)
    for name in ["run_clocklead_pack.ps1","RUN_CLOCKLEAD_PACK_10s.cmd","RUN_CLOCKLEAD_PACK_60s.cmd"]:
        shutil.copy2(HERE/name,PACK/name)
    shutil.copy2(ROOT/"coach3/LICENSE",PACK/"LICENSE")
    shutil.copy2(ROOT/"tools/coach31_release/COZY-CHESS-LICENSE.txt",PACK/"COZY-CHESS-LICENSE.txt")
    fastchess,book=external_tools()
    assert sha(book)=="5835239f88cc2c7511b177c32392a69f3ede21819cf0616f80a7f907cd21d17e"
    checked=[smoke(fastchess,book,tc) for tc in ["10+0.1","60+0.6"]]
    manifest={"base":"8be187e301062810d0acd5d743971f54d37ff70b","verifiedRuntimeSource":"42948221cec9cf81a567ec8abb2031f84f9cf4ac","verificationRun":50394765198,"packSource":subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip(),
      "candidate":{"file":"coach32-clocklead-v3.exe","sha256":sha(PACK/"coach32-clocklead-v3.exe"),"build":record},
      "control":{"file":"Coach-3.1.0.exe","sha256":sha(PACK/"Coach-3.1.0.exe"),"source":"v3.1.0/8be187e"},
      "pgoOffProof":proof,"smoke":checked,"realMatch":PINS["local"],"status":"Candidate only; no real1500-game run started"}
    dump(PACK/"MANIFEST.json",manifest)
    dump(PACK/"CANDIDATE-BUILD.json",record)
    (PACK/"README.md").write_text(f"""# Clock lead extension candidate versus released Coach3.1.0
Candidate source: {manifest['packSource']}; frozen control8be187e (published EXE).
Candidate default option is OFF; launcher sets ClockLeadExtension=true for A only.
No version bump: both identify3.1.0; file labels, source and hashes distinguish candidate.
Both engines KStrue, TMV2false, Hash16, OpeningVarietyfalse,1search thread.
Candidate built Rust1.100.1 PGO x86-64-v3, same release recipe, no PEXT.
Default-OFF PGO matches official release on all57 depth10 search responses; only new option declaration differs.
Eligibility: after move12, own>=5s, lead>=max(1s,20%own), plus recent bestmove change or score drop>=20cp.
Soft only +25%, hard UNCHANGED; same reserves/overhead and tighter hard polling when eligible.
No guarantee against OS scheduling/GUI/network stalls; don't change Move Overhead for this experiment.

Double-click RUN_CLOCKLEAD_PACK_10s.cmd;60s launcher uses60+0.6.
Each1500games/750paired starts,18concurrent likeKS pack,8moves_v3, resume and pentanomial reporting.
The helper finds existing fastchess.exe/book or prompts; they are not redistributed.
BookSHA5835239f88cc2c7511b177c32392a69f3ede21819cf0616f80a7f907cd21d17e is checked.
Two-game clock check and Enter confirmation precede the full run.
Rule: >50%pass;48-50%near miss with one retest;<48%reject.
Expected roughly30-90minutes at10+0.1 and3-9hours at60+0.6, CPU/game-length dependent.

CI ran20smoke games atEACH10+0.1 and60+0.6,4concurrent,10paired starts, seed{PINS['smoke']['openingSeed']}.
See MANIFEST for W-D-L, lowest observed clock and time/crash/illegal flags.
These are startup/clock-safety smokes, not strength acceptance. No real1500games launched.
Telemetry's55%is initialsoft/hard, NOT averageelapsed/soft. Raw telemetry summaries are kept in CI artifacts.
No G2/PV-cache/nonpawn code, release or defaults changed.
""")
    # Future builds use the same SPRT contract as the frozen-byte overlays.
    sys.path.insert(0,str(ROOT/"tools/coach_pack_template"))
    from repack import install_template
    install_template(PACK,"clocklead",{
        "candidateName":A,"controlName":B,
        "candidateOptions":"ClockLeadExtension=true;TimeManagerV2=false;KingSafety=true",
        "controlOptions":"TimeManagerV2=false;KingSafety=true",
        "tag":"clocklead_vs_31","clocks":["10+0.1","60+0.6"]})
    archive=OUT/"coach32-clocklead-pack.zip"
    with zipfile.ZipFile(archive,"w",compression=zipfile.ZIP_DEFLATED) as z:
        for p in PACK.iterdir():z.write(p,p.name)
    result={"source":manifest["packSource"],"file":archive.name,"zipSha256":sha(archive),
        "candidateSha256":manifest["candidate"]["sha256"],"baselineSha256":manifest["control"]["sha256"],
        "pgoOffProof":proof,"smoke":checked,"realGamesStarted":0}
    dump(OUT/"PACK-SUMMARY.json",result);print("CLOCKLEAD_PACK "+json.dumps(result),flush=True)

if __name__=="__main__":main()
