"""Metadata-only HOLD repack. No engine execution, build or games."""
import hashlib
import json
from pathlib import Path
import zipfile

root = Path.cwd()
archives = list((root / "source-pack").rglob("coach32-g2-pack.zip"))
assert len(archives) == 1
old = archives[0]
digest = lambda b: hashlib.sha256(b).hexdigest()
assert digest(old.read_bytes()) == "8ec28be8fe8c27ad3e8b08a0984527c6955f676b629db3d20a173e5d0176aa1b"
with zipfile.ZipFile(old) as z:
    files = {name: z.read(name) for name in z.namelist()}
manifest = json.loads(files["MANIFEST.json"])
for label in ["candidate", "control"]:
    entry = manifest[label]
    assert digest(files[entry["file"]]) == entry["sha256"]
manifest["historicalParityVerified"] = False
manifest["historicalParityPending"] = ["05/lab05_jobs.tsv", "05/search_default.tsv", "05/draw_depth.tsv"]
manifest["status"] = "HOLD: frozen Muse 110/16/18 checks pending AND KS60 PASS required"
manifest["originalSmokeRun"] = 50341651910
manifest["metadataOnlyRepack"] = True
files["MANIFEST.json"] = (json.dumps(manifest, indent=2) + "\n").encode()
ps = files["run_g32_pack.ps1"].decode()
anchor = "$here = Split-Path -Parent $MyInvocation.MyCommand.Path"
assert ps.count(anchor) == 1
ps = ps.replace(anchor, anchor + '''
$gate = Get-Content -LiteralPath (Join-Path $here "MANIFEST.json") -Raw | ConvertFrom-Json
if (-not $gate.historicalParityVerified) {
    throw "HOLD: frozen Muse 110/16/18 fixtures have not been checked. No games started. Obtain a verified replacement pack first."
}
''')
files["run_g32_pack.ps1"] = ps.encode()
notice = """# HOLD - exact historical parity fixtures still required

This archive is NOT cleared for real matches yet. The launchers fail closed until the exact
Muse checkpoint-3 lab05_jobs.tsv / search_default.tsv / draw_depth.tsv checks are completed.
The files' hashes exist in the repository, but the input data were not available.
Current full 37/815/280/327 packs and RC57 passed; they are not relabelled as those older sets.
Sir's KS60 PASS is also required. Supply the frozen fixtures for a verification/repack;
do not bypass this metadata gate or treat the 20-game smoke as strength acceptance.

This is a metadata-only repack of CI 50341651910. Engine bytes are unchanged and no
new games were played. The original smoke remains 7 wins / 3 draws / 10 losses, with
zero time losses/crashes/illegal moves. See original build/smoke records.

---
"""
files["README.md"] = notice.encode() + files["README.md"]
out = root / "held-output"
out.mkdir()
dest = out / "coach32-g2-pack.zip"
with zipfile.ZipFile(dest, "w", compression=zipfile.ZIP_DEFLATED) as z:
    for name, data in files.items():
        z.writestr(name, data)
result = {"zipSha256": digest(dest.read_bytes()), "originalPackRun": 50341651910,
          "originalZipSha256": digest(old.read_bytes()), "newGames": 0, "rebuiltEngines": 0,
          "candidateSha256": manifest["candidate"]["sha256"], "controlSha256": manifest["control"]["sha256"],
          "status": manifest["status"]}
(out / "HOLD-REPACK.json").write_text(json.dumps(result, indent=2) + "\n")
print("G32_HELD_REPACK " + json.dumps(result), flush=True)
