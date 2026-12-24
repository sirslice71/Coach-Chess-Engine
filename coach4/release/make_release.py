"""Build and check a Coach 4.x release. Never tags or publishes.

The version is the one in coach3/Cargo.toml. What it does, from the
repository root:

0. Refuses to start while a match or training runs (fastchess,
   coach4-trainer, coach4-datagen), since a build would disturb their clocks.
   With --check-summary, also refuses unless the release check (the new net
   against the last release's net, run_net_vs_net.ps1 -Measure) measured at
   least --bar Elo, 30 by default (Sir's release rule, Dec 22-23).
1. Checks that coach3/ has no uncommitted changes (the exe must come from a
   commit).
2. Builds the PGO match engine with the release net built in:
   coach3/scripts/build_pgo.py --cpu x86-64-v3 --nnue NET (needs
   llvm-profdata: `rustup component add llvm-tools-preview`).
   With --no-pgo it builds the same engine without PGO instead.
3. Builds a plain engine (no net built in) the same way, as a control.
4. Checks the release exe over UCI: id name "Coach <version>", the built-in net
   is the default and loads, ClockLeadExtension is on by default, the 37
   search jobs give byte-identical answers twice in a row, the same answers
   as the control engine with the same net loaded from the file, and a timed
   search answers with a move.
5. Writes the release folder: Coach-<version>.exe, its .sha256, LICENSE,
   THIRD_PARTY_NOTICES.md, the release notes (with {{NET_SHA}}, {{EXE_SHA}},
   {{COMMIT}} and the release check's {{CHECK_ELO}}, {{CHECK_GAMES}} and
   {{CHECK_SCORE}} filled in) and RELEASE-RECORD.json.

Usage:
  python coach4/release/make_release.py --net PATH --out DIR [--hidden N]
         [--check-summary SUMMARY.txt] [--bar 30] [--prev-net-sha8 a7109845] [--no-pgo]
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

ROOT = Path(__file__).resolve().parents[2]
CRATE = ROOT / "coach3"
_found = re.search(r'^version = "([^"]+)"', (CRATE / "Cargo.toml").read_text(), re.M)
if not _found:
    raise SystemExit("coach3/Cargo.toml has no version line")
VERSION = _found.group(1)
NAME = f"Coach {VERSION}"
BUSY = ("fastchess", "coach4-trainer", "coach4-datagen")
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


def busy_processes():
    if os.name != "nt":
        return []
    out = subprocess.run(["tasklist", "/fo", "csv", "/nh"], capture_output=True, text=True).stdout
    names = {line.split('","')[0].strip('"').lower() for line in out.splitlines() if line.strip()}
    return sorted(n for n in names if any(n == b + ".exe" for b in BUSY))


def read_check(path: Path, net_sha: str, prev_sha8: str, bar: float) -> dict:
    """The release check's SUMMARY.txt: new net vs the last release's net, every game played."""
    text = path.read_text(errors="replace")
    head = re.search(r"Coach pack: new-([0-9a-f]{8}) .* vs best-([0-9a-f]{8}) .* at (\S+)", text)
    games = re.search(r"^Games: (\d+), new-[0-9a-f]{8} score ([\d.]+)%", text, re.M)
    elo = re.search(r"^\s*Elo: (-?[\d.]+) \+/- ([\d.]+)", text, re.M)
    if not (head and games and elo):
        raise SystemExit(f"{path}: not a finished release-check summary")
    if head.group(1) != net_sha[:8]:
        raise SystemExit(f"{path}: the check played net {head.group(1)}, not this release's net {net_sha[:8]}")
    if head.group(2) != prev_sha8:
        raise SystemExit(f"{path}: the check was against {head.group(2)}, not the last release's net {prev_sha8}")
    if re.search(r"^Not finished:", text, re.M):
        raise SystemExit(f"{path}: the release check has not played all its games yet")
    if re.search(r"^(PASS: SPRT|REJECT: SPRT|UNDECIDED: the SPRT)", text, re.M):
        raise SystemExit(f"{path}: an SPRT match; the release check plays every game (run_net_vs_net.ps1 -Measure)")
    point = float(elo.group(1))
    check = {"summary": str(path), "tc": head.group(3), "games": int(games.group(1)),
             "score_percent": float(games.group(2)), "elo": point, "elo_error95": float(elo.group(2)),
             "against": prev_sha8, "bar": bar}
    if point < bar:
        raise SystemExit(f"Release check: {point:+.2f} +/- {check['elo_error95']:.2f} Elo against {prev_sha8} "
                         f"is below the {bar:g} Elo bar, so no release. Nothing was built.")
    print(f"Release check: {point:+.2f} +/- {check['elo_error95']:.2f} Elo against {prev_sha8} over "
          f"{check['games']} games: at or above the {bar:g} Elo bar.", flush=True)
    return check


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--net", required=True, help="the release net (quantised .bin)")
    ap.add_argument("--out", required=True, help="folder for the release files")
    ap.add_argument("--no-pgo", action="store_true", help="build without PGO (no llvm-profdata needed)")
    ap.add_argument("--hidden", type=int, default=1536, help="expected hidden width of the net (0: any)")
    ap.add_argument("--allow-dirty", action="store_true", help="for testing only")
    ap.add_argument("--check-summary", help="SUMMARY.txt of the release check (run_net_vs_net.ps1 -Measure)")
    ap.add_argument("--bar", type=float, default=30.0, help="Elo the release check must reach (Sir: 30)")
    ap.add_argument("--prev-net-sha8", default="a7109845", help="first 8 hex digits of the last release's net")
    a = ap.parse_args()

    busy = busy_processes()
    if busy:
        raise SystemExit("A match or training is running (" + ", ".join(busy) + "); build the release when it is done.")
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
    release_check = read_check(Path(a.check_summary), net_sha, a.prev_net_sha8, a.bar) if a.check_summary else None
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
        text = notes.read_text(encoding="utf-8")
        fill = {"NET_SHA": net_sha, "NET_FILE": net.name, "EXE_SHA": exe_sha, "COMMIT": head}
        if release_check:
            fill.update({"CHECK_ELO": f"{release_check['elo']:+.2f} ± {release_check['elo_error95']:.2f}",
                         "CHECK_GAMES": f"{release_check['games']:,}",
                         "CHECK_SCORE": f"{release_check['score_percent']:.2f}%"})
        for key, value in fill.items():
            text = text.replace("{{" + key + "}}", value)
        left = sorted(set(re.findall(r"\{\{([A-Z_]+)\}\}", text)))
        if left:
            raise SystemExit("release notes still have blanks: " + ", ".join(left))
        (out / notes.name).write_text(text, encoding="utf-8")
    record = {"version": VERSION, "source_commit": head, "net": {"file": net.name, "sha256": net_sha},
              "exe": {"file": name, "sha256": exe_sha}, "build": build_record, "checks": report,
              "release_check": release_check, "tagged": False, "published": False}
    (out / "RELEASE-RECORD.json").write_text(json.dumps(record, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    print(f"READY: {final}\nSHA-256: {exe_sha}\nNothing was tagged or published.", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
