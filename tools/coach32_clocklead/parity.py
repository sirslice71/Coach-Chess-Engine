"""Disabled-feature byte checks against frozen RC; no games."""
import hashlib
import json
import re
import tomllib
from pathlib import Path
import subprocess
import sys
import chess

ROOT = Path.cwd()
OUT = ROOT / "clocklead-evidence"
OUT.mkdir(exist_ok=True)
BASE = ROOT / ".rc-base" / "coach3"
SRC = ROOT / "coach3"
TARGET = ROOT / ".clocklead-parity-target"
BUILD_FEATURES = {}

def run(command, **kwargs):
    return subprocess.run(command, check=True, **kwargs)

def sha(data):
    return hashlib.sha256(data).hexdigest()

def build(crate, label):
    manifest = tomllib.loads((crate / "Cargo.toml").read_text())
    assert manifest["features"]["default"] == ["coach3-corrhist", "coach3-king-safety"]
    target = TARGET / label
    done = run(["cargo", "build", "--release", "--locked", "--lib", "--bin", "coach2-search-lab",
                "--bin", "coach2-uci", "--target-dir", str(target), "--message-format=json"],
               cwd=crate, capture_output=True, text=True)
    print(done.stderr, flush=True)
    artifacts = [json.loads(line) for line in done.stdout.splitlines() if line.startswith("{")]
    libs = [Path(name) for item in artifacts if item.get("reason") == "compiler-artifact"
            and item["target"]["name"] == "coach_engine" for name in item["filenames"] if name.endswith(".rlib")]
    assert len(libs) == 1
    library = next(item for item in artifacts if item.get("reason") == "compiler-artifact"
                   and item["target"]["name"] == "coach_engine")
    features = set(library["features"])
    assert {"coach3-corrhist", "coach3-king-safety"} <= features
    assert "corrhist-mateguard-medium" not in features
    BUILD_FEATURES[label] = sorted(features)
    suffix = ".exe" if sys.platform == "win32" else ""
    # Cargo resolves every transitive dependency of the public-API driver.
    # The engine checkout is not edited or patched for this diagnostic.
    driver = target / "virtual-driver"
    (driver / "src").mkdir(parents=True, exist_ok=True)
    dependency_path = json.dumps(str(crate.resolve()))
    (driver / "Cargo.toml").write_text(
        '[package]\nname="coach32-virtual"\nversion="0.1.0"\nedition="2021"\n'
        '[dependencies]\ncoach-engine={path=' + dependency_path + '}\n'
        '[profile.release]\nlto="thin"\ncodegen-units=1\n'
    )
    (driver / "src/main.rs").write_bytes((ROOT / "tools/coach32_clocklead/uci_virtual.rs").read_bytes())
    run(["cargo", "generate-lockfile", "--manifest-path", str(driver / "Cargo.toml")])
    driver_target = target / "virtual-target"
    run(["cargo", "build", "--release", "--locked", "--manifest-path", str(driver / "Cargo.toml"),
         "--target-dir", str(driver_target)])
    virtual = driver_target / "release" / ("coach32-virtual" + suffix)
    return {"lab": target / "release" / ("coach2-search-lab" + suffix),
            "uci": target / "release" / ("coach2-uci" + suffix), "virtual": virtual}

def observe(exe, payload, switch=()):
    return run([str(exe), *switch], input=payload, capture_output=True, timeout=1800).stdout

def main():
    assert run(["git", "rev-parse", "HEAD"], cwd=ROOT / ".rc-base", capture_output=True,
               text=True).stdout.strip() == "8be187e301062810d0acd5d743971f54d37ff70b"
    a, b = build(BASE, "rc"), build(SRC, "disabled")
    records = []
    proof37 = []
    for name, switch in [("coach2-search-jobs.tsv", ()), ("coach2-clock-jobs.tsv", ("--clock",)),
                         ("coach2-vclock-jobs.tsv", ("--vclock",))]:
        payload = (SRC / "reference-inputs" / name).read_bytes()
        assert payload == (BASE / "reference-inputs" / name).read_bytes()
        left, right = observe(a["lab"], payload, switch), observe(b["lab"], payload, switch)
        (OUT / (name + ".rc.jsonl")).write_bytes(left)
        (OUT / (name + ".disabled.jsonl")).write_bytes(right)
        assert left == right, name
        if name == "coach2-search-jobs.tsv":
            baseline = [json.loads(line) for line in left.splitlines()]
            disabled = [json.loads(line) for line in right.splitlines()]
            for rc, off in zip(baseline, disabled, strict=True):
                fields = lambda row: {"bestmove": row["best"], "score": row["score"],
                                      "nodes": row["nodes"], "pv": row["pv"]}
                assert fields(rc) == fields(off)
                proof37.append({"id": rc["id"], "rc": fields(rc), "clockLeadOff": fields(off)})
        records.append({"pack": name, "rows": len(right.splitlines()), "byteIdentical": True,
                        "inputSha256": sha(payload), "outputSha256": sha(right)})
    stream = []
    for line in (SRC / "reference-inputs/coach2-uci-script.tsv").read_text().splitlines():
        if line.strip():
            session, ident, mode, command = line.split("\t", 3)
            stream.append(session + "\t" + ident + "\t" + command)
    payload = ("\n".join(stream) + "\n").encode()
    left, right = observe(a["virtual"], payload), observe(b["virtual"], payload)
    (OUT / "uci.rc.txt").write_bytes(left)
    (OUT / "uci.disabled.txt").write_bytes(right)
    assert left == right, "complete virtual UCI command stream"
    records.append({"pack": "coach2-uci-script.tsv", "commands": len(stream), "byteIdentical": True,
                    "inputSha256": sha(payload), "outputSha256": sha(right)})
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
    commands = ["uci", "setoption name Hash value 16", "setoption name OpeningVariety value false"]
    for ident, board in cases:
        position = "position fen " + board.root().fen()
        if board.move_stack:
            position += " moves " + " ".join(m.uci() for m in board.move_stack)
        commands += ["ucinewgame", position, "go depth 10", "isready"]
    payload = ("\n".join(commands + ["quit"]) + "\n").encode()
    left, right = observe(a["uci"], payload), observe(b["uci"], payload)
    (OUT / "rc57.rc.txt").write_bytes(left)
    (OUT / "rc57.disabled.txt").write_bytes(right)
    option = b"option name ClockLeadExtension type check default false\n"
    assert right.count(option) == 1 and option not in left
    right = right.replace(option, b"")
    assert left == right, "57 RC depth-10 UCI observations"
    assert "option name KingSafety type check default true" in right.decode().splitlines()
    assert "option name TimeManagerV2 type check default false" in right.decode().splitlines()
    def parse57(data):
        lines = data.decode().splitlines()
        info = [line for line in lines if line.startswith("info depth ")]
        moves = [line.split()[1] for line in lines if line.startswith("bestmove ")]
        assert len(info) == len(moves) == 57
        parsed = []
        for (ident, board), text, bestmove in zip(cases, info, moves, strict=True):
            match = re.fullmatch(r"info depth (\d+) score (cp|mate) (-?\d+)(?: (?:lowerbound|upperbound))? nodes (\d+)(?: pv (.*))?", text)
            assert match, text
            row = {"id": ident, "depth": int(match[1]), "scoreKind": match[2],
                   "score": int(match[3]), "nodes": int(match[4]), "bestmove": bestmove,
                   "pv": (match[5] or "").split()}
            replay = board.copy()
            for move in row["pv"]:
                replay.push_uci(move)
            parsed.append(row)
        return parsed
    rc57, off57 = parse57(left), parse57(right)
    assert rc57 == off57
    field_proof = {"rcBase": "8be187e301062810d0acd5d743971f54d37ff70b",
                   "source": run(["git", "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip(),
                   "buildFeatures": BUILD_FEATURES, "clockLeadOff": True, "kingSafetyOn": True,
                   "fields": ["bestmove", "score", "nodes", "pv"],
                   "search37": proof37,
                   "rc57": [{"id": a["id"], "rc": a, "clockLeadOff": b} for a, b in zip(rc57, off57, strict=True)]}
    assert len(proof37) == 37
    (OUT / "required37-and-rc57-proof.json").write_text(json.dumps(field_proof, indent=2) + "\n")
    for row in proof37:
        print("CLOCKLEAD_OFF_37_ROW " + json.dumps(row), flush=True)
    for row in field_proof["rc57"]:
        print("CLOCKLEAD_OFF_57_ROW " + json.dumps(row), flush=True)
    print("CLOCKLEAD_OFF_REQUIRED_PROOF " + json.dumps({"rcBase": field_proof["rcBase"], "source": field_proof["source"],
          "buildFeatures": BUILD_FEATURES, "search37": 37, "rc57": 57, "differentRows": 0,
          "wholeOutputByteIdentical": True, "clockLeadOff": True, "kingSafetyOn": True}), flush=True)
    best = [line.split()[1] for line in right.decode().splitlines() if line.startswith("bestmove ")]
    assert len(best) == 57
    for (ident, board), move in zip(cases, best):
        assert chess.Move.from_uci(move) in board.legal_moves, ident
    records.append({"pack": "rc57-depth10", "rows": 57, "byteIdentical": True,
                    "inputSha256": sha(payload), "outputSha256": sha(right)})
    result = {"source": run(["git", "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip(),
              "rcBase": "8be187e301062810d0acd5d743971f54d37ff70b", "feature": "ClockLeadExtension OFF",
              "packs": records, "clockPolicy": "UCI virtual driver: base0ms + nodes*0.1ms; no wall-clock normalization"}
    (OUT / "disabled-parity.json").write_text(json.dumps(result, indent=2) + "\n")
    print("CLOCKLEAD_DISABLED_PARITY " + json.dumps(result), flush=True)

if __name__ == "__main__":
    main()
