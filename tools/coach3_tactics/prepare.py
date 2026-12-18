"""Pinned binary/suite preflight; no engine source edits and no games."""
import hashlib
import json
from pathlib import Path
import platform
import urllib.request
import zipfile
import chess
import chess.engine

ROOT = Path.cwd()
OUT = ROOT / "bench-input"
OUT.mkdir(exist_ok=True)

def dump(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")

def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": "Coach-tactics-diagnostic/1.0"})
    with urllib.request.urlopen(request, timeout=90) as response:
        return response.read()

def sha(data):
    return hashlib.sha256(data).hexdigest()

# Reuse the exact PGO pack executables rather than introducing retraining variance.
for directory in ("ks-input", "nph-input", "g2-input"):
    folder = ROOT / directory
    for archive in list(folder.rglob("*.zip")):
        with zipfile.ZipFile(archive) as z:
            for name in z.namelist():
                assert not Path(name).is_absolute() and ".." not in Path(name).parts
            z.extractall(archive.parent / "unpacked")

release_sha = "a267103d6e24d897752f3880c779f33ca82c9ab849a8f510afc99c9382b35e67"
release_url = "https://github.com/sirslice71/Coach-Chess-Engine/releases/download/v3.0.0/Coach-3.0.0.exe"
release = fetch(release_url)
assert sha(release) == release_sha
(OUT / "release.exe").write_bytes(release)
engines = [
    {"id": "release", "commit": "c9578b6a66c74c3d269db01d9be2b978589b0379", "feature": "coach3-corrhist",
     "sha256": release_sha, "source": release_url, "options": {}},
]
for label, folder, filename, commit, feature, options in [
    ("KS", "ks-input", "coach3-v3.exe", "bbfcf8405cce16444084eaf9fc1c2ed73fb43300",
     "coach3-corrhist,coach3-king-safety", {"KingSafety": True}),
    ("NPH", "nph-input", "coach3-half-v3.exe", "655af3c98719c7b10204dfb2095442bec8ce197e",
     "corrhist-nonpawn-half", {}),
    ("G2", "g2-input", "coach3-g2-v3.exe", "e42696937ad5dcb3ccb85b79022ccf6de9a0defb",
     "corrhist-mateguard-medium", {}),
]:
    paths = list((ROOT / folder).rglob(filename))
    assert paths, (label, filename, [str(p) for p in (ROOT / folder).rglob("*")])
    data = paths[0].read_bytes()
    assert all(p.read_bytes() == data for p in paths)
    (OUT / (label + ".exe")).write_bytes(data)
    if label == "G2":
        assert sha(data) == "879fd368e452cbc676bf215b60729645483335206e786fce79a85efc10d242de"
    engines.append({"id": label, "commit": commit, "feature": feature, "options": options,
                    "sha256": sha(data), "source": str(paths[0].relative_to(ROOT))})
    for p in (ROOT / folder).rglob("*"):
        if p.is_file() and (p.name.endswith("build.json") or p.name in
                           ["SOURCE-COMMIT.txt", "G2-BUILD.json", "MANIFEST.json"]):
            target = OUT / (label + "-provenance-" + p.name)
            target.write_bytes(p.read_bytes())

sts_root = "https://raw.githubusercontent.com/fsmosca/STS-Rating/4e36977090c3a93ea57d5f34e13e42df422634d3/"
sts_url = sts_root + "STS1-STS15_LAN_v3.epd"
sts = fetch(sts_url)
license_data = fetch(sts_root + "LICENSE")
assert b"MIT License" in license_data and b"Copyright (c) 2019 fsmosca" in license_data
(OUT / "STS1-STS15_LAN_v3.epd").write_bytes(sts)
(OUT / "STS-Rating-LICENSE.txt").write_bytes(license_data)
lines = [line for line in sts.decode("utf-8-sig").splitlines() if line.strip()]
assert len(lines) == 1500
for line in lines:
    board, ops = chess.Board.from_epd(line)
    assert board.is_valid() and ops.get("bm")
    san_points = {}
    for item in ops["c0"].split(","):
        move, points = item.strip().rsplit("=", 1)
        san_points[board.parse_san(move).uci()] = int(points)
    lan_points = dict(zip(ops["c9"].split(), map(int, ops["c8"].split()), strict=True))
    assert san_points == lan_points and max(san_points.values()) == 10
    assert all(chess.Move.from_uci(move) in board.legal_moves for move in lan_points)
suites = [{"id": "STS", "file": "STS1-STS15_LAN_v3.epd", "count": 1500,
           "sha256": sha(sts), "url": sts_url, "permission": "MIT repository licence; original-point STS 1-15 v3, credited to Dann Corbit and Swaminathan in upstream README.",
           "licenseUrl": sts_root + "LICENSE", "licenseSha256": sha(license_data)}]
# The author shared WACSilver200 in this thread for engine testing, but no
# explicit reusable-data licence could be verified. Do not silently substitute WAC300.
wac = {"id": "WAC2018", "file": "WACSilver200.epd", "status": "skipped",
       "url": "https://talkchess.com/viewtopic.php?t=67469",
       "sha256": None, "reason": "No explicit suite licence verified; original download not yet obtained. Skipped under requested permission gate; no classic WAC-300 substitute."}
try:
    html = fetch(wac["url"])
    wac["sourcePageSha256"] = sha(html)
except Exception as error:
    wac["sourceFetchError"] = str(error)

class Capture(chess.engine.UciProtocol):
    def __init__(self):
        super().__init__()
        self.wire = []
    def send_line(self, line):
        self.wire.append(">> " + line)
        super().send_line(line)
    def line_received(self, line):
        self.wire.append("<< " + line)
        super().line_received(line)

for entry in engines:
    executable = str((OUT / (entry["id"] + ".exe")).resolve())
    with chess.engine.SimpleEngine.popen(Capture, executable, timeout=120) as engine:
        options = {"Hash": 16, "OpeningVariety": False, **entry["options"]}
        if "TimeManagerV2" in engine.options:
            options["TimeManagerV2"] = False
        if "Threads" in engine.options:
            options["Threads"] = 1
        engine.configure(options)
        entry["configuredOptions"] = options
        entry["uciId"] = engine.id
        entry["threads"] = 1
        for mode, limit in [("nodes", chess.engine.Limit(nodes=200000)),
                            ("depth", chess.engine.Limit(depth=10))]:
            engine.protocol.wire.clear()
            played = engine.play(chess.Board(), limit, game=object())
            trace = engine.protocol.wire.copy()
            entry[mode + "Preflight"] = {"bestmove": played.move.uci() if played.move else None,
                                        "wire": trace}
            if mode == "nodes":
                entry["nodesSupported"] = played.move in chess.Board().legal_moves
                assert not entry["nodesSupported"], "Node support changed: revisit frozen protocol evidence"
            else:
                assert played.move in chess.Board().legal_moves
                entry["depthSupported"] = True
manifest = {"engines": engines, "suites": suites, "skippedSuites": [wac],
            "nodePass": "unsupported by v3.0.0", "deterministicReplacement": "depth 10, repeated twice",
            "pythonChess": chess.__version__, "host": platform.platform(),
            "settings": {"Hash": 16, "threads": 1, "ucinewgame": "unique game object every position",
                         "timeSeconds": 1, "depth": 10, "repeats": 2,
                         "moveOverhead": "engine default unchanged (go movetime 1000)"}}
dump(OUT / "manifest.json", manifest)
print("TACTICS_MANIFEST " + json.dumps(manifest), flush=True)
