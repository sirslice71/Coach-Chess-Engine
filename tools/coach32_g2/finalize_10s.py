"""Metadata-only 10+0.1 pack finalization; unchanged tested PGO engines, no new games."""
import hashlib
import json
from pathlib import Path
import zipfile

ROOT = Path.cwd()
sha = lambda data: hashlib.sha256(data).hexdigest()
archives = list((ROOT / "source-pack").rglob("coach32-g2-pack.zip"))
assert len(archives) == 1
archive = archives[0]
assert sha(archive.read_bytes()) == "8ec28be8fe8c27ad3e8b08a0984527c6955f676b629db3d20a173e5d0176aa1b"
with zipfile.ZipFile(archive) as z:
    files = {name: z.read(name) for name in z.namelist()}
gate_paths = list((ROOT / "parity-proof").rglob("disabled-parity.json"))
field_paths = list((ROOT / "parity-proof").rglob("required37-and-rc57-proof.json"))
assert len(gate_paths) == len(field_paths) == 1
gate, fields = json.loads(gate_paths[0].read_text()), json.loads(field_paths[0].read_text())
BASE = "dca6839392a6521b7975cacc4c9b3629dd5a624d"
assert gate["rcBase"] == fields["rcBase"] == BASE
assert gate["source"] == fields["source"] == "545db6fa1d36891ea8649f842df57504d98b80e1"
assert fields["g2Off"] is True and fields["kingSafetyOn"] is True
assert len(fields["search37"]) == 37 and len(fields["rc57"]) == 57
assert all(row["rc"] == row["g2Off"] for row in fields["search37"] + fields["rc57"])
for features in fields["buildFeatures"].values():
    assert {"coach3-corrhist", "coach3-king-safety"} <= set(features)
    assert "corrhist-mateguard-medium" not in features
counts = {item["pack"]: item.get("rows", item.get("commands")) for item in gate["packs"]}
assert counts == {"coach2-search-jobs.tsv": 37, "coach2-clock-jobs.tsv": 815,
                  "coach2-vclock-jobs.tsv": 280, "coach2-uci-script.tsv": 327, "rc57-depth10": 57}
assert all(item["byteIdentical"] for item in gate["packs"])
manifest = json.loads(files["MANIFEST.json"])
for role, expected in [("candidate", "56a0e28cd489d217c0b84165fad020acb477ae4877f1e9b4542ae04e9ba28342"),
                       ("control", "146313de7adb99037c2e81c3d2b5404f87e450512c1f3f5c6615f59ba2d2f724")]:
    assert sha(files[manifest[role]["file"]]) == manifest[role]["sha256"] == expected
assert manifest["rcBase"] == BASE
assert manifest["smoke"]["games"] == 20 and manifest["smoke"]["tc"] == "10+0.1"
assert manifest["smoke"]["timeLosses"] == manifest["smoke"]["crashes"] == manifest["smoke"]["illegalMoves"] == 0
manifest["parityGateCleared"] = True
manifest["parityPolicy"] = {
    "approvedBy": "Sir", "policy": "Current complete packs plus RC57 replace older Muse110/16/18 for this pack",
    "proofRun": 50354700170, "proofSource": "545db6fa1d36891ea8649f842df57504d98b80e1", "rcBase": BASE,
    "fieldProof": "required37-and-rc57-proof.json", "wholeOutputByteIdentical": True,
    "historicalChecks": "Sir reports Muse report20 validated G2; Muse will rerun if it becomes a 3.2 candidate. Not independently rerun here."}
manifest["realMatch"] = {"games": 1500, "pairs": 750, "tc": "10+0.1", "concurrency": 18,
                         "hashMB": 16, "book": "8moves_v3.pgn", "kingSafety": True,
                         "TimeManagerV2": False, "OpeningVariety": False,
                         "passRule": ">50% PASS; 48-50% near miss, one retest; <48% reject"}
manifest["status"] = "Ready for Sir's PC after KS60 PASS; no real 1500-game run started"
manifest["originalSmokeRun"] = 50341651910
manifest["metadataOnlyRepack"] = True
files["MANIFEST.json"] = (json.dumps(manifest, indent=2) + "\n").encode()
files["DISABLED-PARITY.json"] = gate_paths[0].read_bytes()
files["OFF-37-RC57-PROOF.json"] = field_paths[0].read_bytes()
files.pop("RUN_G32_G2_PACK_60s.cmd")
ps = files["run_g32_pack.ps1"].decode()
anchor = "$here = Split-Path -Parent $MyInvocation.MyCommand.Path"
assert ps.count(anchor) == 1
ps = ps.replace(anchor, anchor + '''
$gate = Get-Content -LiteralPath (Join-Path $here "MANIFEST.json") -Raw | ConvertFrom-Json
if (-not $gate.parityGateCleared) { throw "Current RC parity gate is not cleared; no games started." }
if ($TC -ne "10+0.1") { throw "This pack is the 10+0.1 test only." }
''')
book_anchor = '$Book = Resolve-PackFile $Book "8moves_v3.pgn" "the 8moves_v3 opening book"'
assert ps.count(book_anchor) == 1
ps = ps.replace(book_anchor, book_anchor + '''
    if ((Get-FileHash -LiteralPath $Book -Algorithm SHA256).Hash.ToLowerInvariant() -ne $manifest.smoke.bookSha256) {
        throw "Opening book differs from the pinned 8moves_v3 used in CI; select that exact book."
    }
''')
files["run_g32_pack.ps1"] = ps.encode()
files["README.md"] = f"""# Coach 3.1 RC + G2 medium vs Coach 3.1 RC - 1,500 games

Run on Sir's PC ONLY after Sir confirms KS 60+0.6 PASS. This kit does not tag or release anything.
Extract into a fresh folder; double-click RUN_G32_G2_PACK_10s.cmd.
The runner requests KS60PASS confirmation, checks engine hashes, locates fastchess/8moves_v3,
checks the book SHA-256, runs the normal 2-game clock precheck and waits for Enter before 1,500 games.
The CI smoke below is already complete; do not reroll it for a better score.

A: coach32-g2-v3.exe - frozen RC {BASE} + only corrhist-mateguard-medium.
B: coach31-rc-v3.exe - that same frozen RC, KS on, no G2.
Both are Rust1.100.1 PGO x86-64-v3 (no PEXT), Hash16, KingSafety=true,
TimeManagerV2=false, OpeningVariety=false, one search thread per engine.
Version identity remains base 3.0.0; file labels/source/SHA distinguish this experiment.
Candidate SHA-256: {manifest['candidate']['sha256']}
Control SHA-256: {manifest['control']['sha256']}

10+0.1, concurrency18 like KS pack; 750 opening pairs / 1,500 games.
8moves_v3.pgn SHA-256: {manifest['smoke']['bookSha256']}
Random opening order, each start played with both colours; resume and pentanomial reports retained.
fastchess and the book are reused from the PC, not redistributed. CI tested fastchess1.8.3-alpha.
Expected run time roughly 30-90 minutes, depending on CPU and game lengths.
Pass >50%; 48-50% near miss with one retest; <48% reject. Candidate A's perspective.

Required extra proof: feature OFF, KS ON, vs unmodified RC dca6839:
37 search rows and RC57 have identical bestmove, score, nodes and PV; complete output is byte-identical.
Fresh CI 50354700170 also passed current 815 clock / 280 virtual-clock / 327 UCI packs.
Per Sir, these current packs are the gate; older Muse110/16/18 are not required for this pack.
Their external Muse report20 validation is Sir-reported, not a new independent claim here.
See OFF-37-RC57-PROOF.json and DISABLED-PARITY.json.

20-game smoke: 7 wins / 3 draws / 10 losses (42.5%), 10 paired starts, 10+0.1, concurrency4,
zero time losses/crashes/illegal moves. CI https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50341651910
This is startup/completion evidence ONLY, not strength acceptance. No new smoke or real match was run
for this packaging step; engine bytes are unchanged from that tested pack. No tag/release/merge.
""".encode()
OUT = ROOT / "ten-second-output"
OUT.mkdir()
dest = OUT / "coach32-g2-10s-pack.zip"
with zipfile.ZipFile(dest, "w", compression=zipfile.ZIP_DEFLATED) as z:
    for name, data in files.items():
        z.writestr(name, data)
summary = {"zipSha256": sha(dest.read_bytes()), "proofRun": 50354700170, "proofSource": "545db6fa1d36891ea8649f842df57504d98b80e1",
           "originalSmokeRun": 50341651910, "newGames": 0, "rebuiltEngines": 0,
           "candidateSha256": manifest["candidate"]["sha256"], "controlSha256": manifest["control"]["sha256"],
           "parityGateCleared": True, "realGamesStarted": 0, "tc": "10+0.1", "games": 1500,
           "concurrency": 18, "status": manifest["status"]}
(OUT / "PACK-SUMMARY.json").write_text(json.dumps(summary, indent=2) + "\n")
print("G2_TEN_SECOND_PACK " + json.dumps(summary), flush=True)
