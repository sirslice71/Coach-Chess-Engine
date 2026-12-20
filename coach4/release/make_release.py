"""Build and check the Coach 4.0.0 release files. Never tags or publishes.

What it does, from the repository root:

1. Checks that coach3/Cargo.toml says 4.0.0 and that coach3/ has no
   uncommitted changes (the exe must come from a commit).
2. Builds the PGO match engine with the release net built in:
   coach3/scripts/build_pgo.py --cpu x86-64-v3 --nnue NET (needs
   llvm-profdata: `rustup component add llvm-tools-preview`).
   With --no-pgo it builds the same engine without PGO instead.
3. Builds a plain engine (no net built in) the same way, as a control.
4. Checks the release exe over UCI: id name "Coach 4.0.0", the built-in net
   is the default and loads, ClockLeadExtension is on by default, the 37
   search jobs give byte-identical answers twice in a row, the same answers
   as the control engine with the same net loaded from the file, and a timed
   search answers with a move.
5. Writes the release folder: Coach-4.0.0.exe, its .sha256, LICENSE,
   THIRD_PARTY_NOTICES.md, the release notes and RELEASE-RECORD.json.

Usage:
  python coach4/release/make_release.py --net PATH --out DIR [--no-pgo]
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

VERSION = "4.0.0"
NAME = f"Coach {VERSION}"
ROOT = Path(__file__).resolve().parents[2]
CRATE = ROOT / "coach3"
EXE = ".exe" if os.name == "nt" else ""
FEATURES = "coach3-corrhist,coach3-king-safety,coach4-nnue"


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(cmd, **kw):
    print("+ " + " ".join(str(c) for c in cmd), flush=True)
    return subprocess.run([str(c) for c in cmd], check=True, **kw)


def cargo_build(target: Path, features: str, env_extra=None) -> Path:
    env = {**os.environ, "RUSTFLAGS": "-C target-cpu=x86-64-v3", **(env_extra or {})}
    run(["cargo", "build", "--release", "--locked", "--no-default-features", "--features", features,
         "--bin", "coach2-uci", "--target-dir", target], cwd=CRATE, env=env)
    return target / "release" / ("coach2-uci" + EXE)


def uci(exe: Path, lines, timeout=3600) -> str:
    payload = "\n".join([*lines, "quit"]) + "\n"
    return subprocess.run([str(exe)], input=payload.encode(), capture_output=True, check=True,
                          timeout=timeout).stdout.decode()


def search_jobs():
    jobs = []
    for line in (CRATE / "reference-inputs/coach2-search-jobs.tsv").read_text().splitlines():
        if line.strip():
            ident, fen, moves, depth = line.split("\t")
            pos = ("position startpos" if fen == "startpos" else "position fen " + fen) + (
                " moves " + moves if moves.strip() else "")
            jobs.append((ident, pos, depth))
    if len(jobs) != 37:
        raise SystemExit(f"expected 37 search jobs, found {len(jobs)}")
    return jobs


def answers(exe: Path, jobs, setup=()):
    lines = ["uci", "setoption name Hash value 16", "setoption name OpeningVariety value false", *setup]
    for _ident, pos, depth in jobs:
        lines += ["ucinewgame", pos, f"go depth {depth}"]
    out = uci(exe, lines)
    groups, current = [], []
    for line in out.splitlines():
        if line.startswith("info depth "):
            current.append(line)
        elif line.startswith("bestmove "):
            groups.append((tuple(current), line))
            current = []
    if len(groups) != len(jobs):
        raise SystemExit(f"{exe}: {len(groups)} answers for {len(jobs)} searches")
    return groups, out


def check(exe: Path, control: Path, net: Path, hidden_expected) -> dict:
    report = {}
    head = uci(exe, ["uci"], timeout=120).splitlines()
    need = [f"id name {NAME}", "id author Sir Slice", "option name EvalFile type string default <embedded>",
            "option name ClockLeadExtension type check default true"]
    missing = [n for n in need if n not in head]
    if missing:
        raise SystemExit("UCI header is missing: " + "; ".join(missing))
    report["uci_header"] = "PASS"

    load = uci(exe, ["uci", "setoption name EvalFile value <embedded>", "isready"], timeout=120)
    m = re.search(r"info string EvalFile <embedded> loaded: \(768 -> (\d+)\)x2 -> 1, QB (\d+)", load)
    if not m:
        raise SystemExit("the built-in net did not report loading:\n" + load)
    report["embedded_net"] = {"hidden": int(m.group(1)), "qb": int(m.group(2))}
    if hidden_expected and int(m.group(1)) != hidden_expected:
        raise SystemExit(f"built-in net is {m.group(1)} wide, expected {hidden_expected}")

    jobs = search_jobs()
    first, _ = answers(exe, jobs)
    second, _ = answers(exe, jobs)
    if first != second:
        raise SystemExit("the release exe gave different answers on a repeat run")
    report["repeat_37_jobs"] = "PASS (identical)"
    ctrl, _ = answers(control, jobs, setup=(f"setoption name EvalFile value {net}",))
    diff = [jobs[i][0] for i, (a, b) in enumerate(zip(first, ctrl)) if a != b]
    if diff:
        raise SystemExit("release exe and control engine with the net file differ on: " + ", ".join(diff))
    report["matches_control_with_net_file"] = "PASS (37 of 37 identical)"

    timed = uci(exe, ["uci", "setoption name OpeningVariety value false", "isready", "ucinewgame",
                      "position startpos moves e2e4 e7e5 g1f3 b8c6",
                      "go wtime 10000 btime 10000 winc 100 binc 100"], timeout=120)
    best = [l for l in timed.splitlines() if l.startswith("bestmove ")]
    if not best or best[-1].split()[1] in ("0000", "(none)"):
        raise SystemExit("timed search gave no move:\n" + timed)
    report["timed_search"] = "PASS (" + best[-1] + ")"
    return report


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--net", required=True, help="the release net (quantised .bin)")
    ap.add_argument("--out", required=True, help="folder for the release files")
    ap.add_argument("--no-pgo", action="store_true", help="build without PGO (no llvm-profdata needed)")
    ap.add_argument("--hidden", type=int, default=1536, help="expected hidden width of the net (0: any)")
    ap.add_argument("--allow-dirty", action="store_true", help="for testing only")
    a = ap.parse_args()

    found = re.search(r'^version = "([^"]+)"', (CRATE / "Cargo.toml").read_text(), re.M)
    if not found or found.group(1) != VERSION:
        raise SystemExit(f"coach3/Cargo.toml does not say version {VERSION}")
    head = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"], check=True, capture_output=True,
                          text=True).stdout.strip()
    dirty = subprocess.run(["git", "-C", str(ROOT), "status", "--porcelain", "--", "coach3"], check=True,
                           capture_output=True, text=True).stdout.strip()
    if dirty and not a.allow_dirty:
        raise SystemExit("coach3/ has uncommitted changes; the release exe must come from a commit:\n" + dirty)

    net = Path(a.net).resolve()
    if not net.is_file():
        raise SystemExit(f"net not found: {net}")
    net_sha = sha(net)
    out = Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    build_root = ROOT / ".release40-build"
    print(f"Coach {VERSION} release build from {head}\nNet: {net}\nNet SHA-256: {net_sha}", flush=True)

    if a.no_pgo:
        exe = cargo_build(build_root / "plain-embed", FEATURES + ",coach4-nnue-embed", {"COACH4_EVALFILE": str(net)})
        build_record = {"pgo": False, "features": FEATURES + ",coach4-nnue-embed", "cpu": "x86-64-v3"}
    else:
        env = {**os.environ, "CARGO_TARGET_DIR": str(build_root / "pgo"), "RUSTFLAGS": ""}
        run([sys.executable, "scripts/build_pgo.py", "--cpu", "x86-64-v3", "--nnue", net], cwd=CRATE, env=env)
        build_record = json.loads((build_root / "pgo" / "pgo-nnue-build.json").read_text())
        if build_record["net"]["sha256"] != net_sha or "coach4-nnue-embed" not in build_record["features"]:
            raise SystemExit("PGO build record does not match the net or features")
        exe = Path(build_record["binaries"]["coach2-uci"]["path"])
        build_record["pgo"] = True
    control = cargo_build(build_root / "control", FEATURES)

    report = check(exe, control, net, a.hidden)

    name = f"Coach-{VERSION}.exe" if os.name == "nt" else f"Coach-{VERSION}"
    final = out / name
    shutil.copy2(exe, final)
    exe_sha = sha(final)
    (out / (name + ".sha256")).write_text(f"{exe_sha}  {name}\n")
    shutil.copy2(CRATE / "LICENSE", out / "LICENSE.txt")
    shutil.copy2(CRATE / "THIRD_PARTY_NOTICES.md", out / "THIRD_PARTY_NOTICES.md")
    notes = ROOT / "coach4" / "release" / f"Coach-{VERSION}-release-notes.md"
    if notes.exists():
        shutil.copy2(notes, out / notes.name)
    record = {"version": VERSION, "source_commit": head, "net": {"file": net.name, "sha256": net_sha},
              "exe": {"file": name, "sha256": exe_sha}, "build": build_record, "checks": report,
              "tagged": False, "published": False}
    (out / "RELEASE-RECORD.json").write_text(json.dumps(record, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    print(f"READY: {final}\nSHA-256: {exe_sha}\nNothing was tagged or published.", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
