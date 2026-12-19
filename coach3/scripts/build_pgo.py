"""Build coach2-uci and coach2-search-lab with profile-guided optimisation (PGO).

The build runs in three stages, each in its own target directory under
target/pgo-*, so an ordinary `cargo build --release` is never touched:
1. an instrumented build (-C profile-generate);
2. a training run: the 37 committed search jobs through coach2-search-lab, and
   the 24 comparison openings through coach2-uci at a fixed depth;
3. the final build (-C profile-use) from the merged profile.

PGO and the CPU level change only how fast the code runs, never what it
computes: the outputs must stay byte-identical, and CI checks the PGO binaries
against every strict parity gate. Features, defaults and version are unchanged.

CPU level (-C target-cpu):
- x86-64-v2 (default): POPCNT and SSE4.2, any x86-64 PC from about 2009 on.
- x86-64-v3: adds AVX2, BMI1/2 and LZCNT (Intel Haswell 2013 on, AMD Zen on).
- native: this machine only; the binary may not start on another CPU.
--pext adds cozy-chess's PEXT sliding attacks; fast on Intel Haswell or later
and AMD Zen 3 or later, slow on AMD Zen 1 and Zen 2. It needs x86-64-v3 or native.

By default this builds the match engine, which includes pawn correction
history (feature coach3-corrhist; made standard for matches by the user on
2026-12-17 after it passed the 1,500-game pack) and the king-danger term
(feature coach3-king-safety, as in 3.1.0; the PGO training alternates the
UCI option, as in 3.1.0). Every build here uses --no-default-features, so
--parity stays free of both. Its stages use
target/pgo-corrhist-*, and its outputs are not expected to match the parity
references. --parity builds the plain Coach 2 port instead (target/pgo-*),
which CI checks against every strict parity gate. --corrhist is still accepted
and means the default.

--nnue PATH builds the Coach 4.0 NNUE match engine instead: the net file
(bullet's quantised.bin) is built into coach2-uci (feature
coach4-nnue-embed, EvalFile default <embedded>), so the UCI training run
profiles the net's code too. Stages use target/pgo-nnue-*, and the record
keeps the net's SHA-256. `setoption name EvalFile value none` in the built
engine goes back to the hand-written evaluation.

Needs the llvm-profdata that matches rustc: `rustup component add llvm-tools-preview`
(or set LLVM_PROFDATA).

Usage: python scripts/build_pgo.py [--cpu x86-64-v2|x86-64-v3|native] [--pext] [--parity] [--nnue PATH] [--depth N]
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BINS = ("coach2-uci", "coach2-search-lab")
LEVELS = ("x86-64-v2", "x86-64-v3", "native")
EXE = ".exe" if os.name == "nt" else ""


def run(command: list[str], **kwargs) -> subprocess.CompletedProcess:
    print("+ " + " ".join(command), flush=True)
    return subprocess.run(command, check=True, **kwargs)


def profdata_tool() -> str:
    if os.environ.get("LLVM_PROFDATA"):
        return os.environ["LLVM_PROFDATA"]
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], check=True, capture_output=True, text=True).stdout.strip()
    host = next(line.split()[1] for line in subprocess.run(["rustc", "-vV"], check=True, capture_output=True,
                                                         text=True).stdout.splitlines() if line.startswith("host:"))
    tool = Path(sysroot) / "lib" / "rustlib" / host / "bin" / ("llvm-profdata" + EXE)
    if not tool.exists():
        sys.exit(f"{tool} not found: run `rustup component add llvm-tools-preview` or set LLVM_PROFDATA")
    return str(tool)


def target_root() -> Path:
    base = os.environ.get("CARGO_TARGET_DIR")
    if not base:
        return ROOT / "target"
    return Path(base) if Path(base).is_absolute() else ROOT / base


def build(target_dir: Path, rustflags: str, features: str, extra_env: dict[str, str] | None = None) -> dict[str, Path]:
    env = {**os.environ, "RUSTFLAGS": (os.environ.get("RUSTFLAGS", "") + " " + rustflags).strip(), **(extra_env or {})}
    command = ["cargo", "build", "--release", "--locked", "--no-default-features", "--features", features, "--target-dir", str(target_dir)]
    for name in BINS:
        command += ["--bin", name]
    run(command, cwd=ROOT, env=env)
    return {name: target_dir / "release" / (name + EXE) for name in BINS}


def uci_training(depth: int, king_safety: bool = False) -> bytes:
    lines = ["uci", "setoption name OpeningVariety value false", "isready"]
    rows = [raw for raw in (ROOT / "reference-inputs/coach2-comparison-openings.tsv").read_text(encoding="utf-8").splitlines() if raw.strip()]
    for index, raw in enumerate(rows):
        moves = raw.split("\t")[1].strip()
        if king_safety:
            lines.append(f"setoption name KingSafety value {'true' if index % 2 else 'false'}")
        lines += ["ucinewgame", f"position startpos moves {moves}", f"go depth {depth}", "isready"]
    lines.append("quit")
    return ("\n".join(lines) + "\n").encode("utf-8")


def train(bins: dict[str, Path], depth: int, king_safety: bool = False) -> None:
    jobs = (ROOT / "reference-inputs/coach2-search-jobs.tsv").read_bytes()
    run([str(bins["coach2-search-lab"])], input=jobs, capture_output=True, timeout=3600)
    done = run([str(bins["coach2-uci"])], input=uci_training(depth, king_safety), capture_output=True, timeout=3600)
    answers = sum(line.startswith(b"bestmove ") for line in done.stdout.splitlines())
    if answers != 24:
        sys.exit(f"training run answered {answers} of 24 searches")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--cpu", choices=LEVELS, default="x86-64-v2")
    parser.add_argument("--pext", action="store_true")
    parser.add_argument("--parity", action="store_true",
                        help="build the plain Coach 2 port for the parity gates (no correction history)")
    parser.add_argument("--corrhist", action="store_true",
                        help="the match engine with correction history (the default)")
    parser.add_argument("--nnue", metavar="PATH",
                        help="build the Coach 4.0 NNUE engine with this quantised.bin built in")
    parser.add_argument("--depth", type=int, default=9, help="UCI training search depth")
    args = parser.parse_args()
    if args.pext and args.cpu == "x86-64-v2":
        parser.error("--pext needs --cpu x86-64-v3 or native")
    if platform.machine().lower() not in ("x86_64", "amd64"):
        parser.error("these CPU levels are for x86-64 machines")
    corrhist = not args.parity
    if args.parity and args.corrhist:
        parser.error("--parity and --corrhist cannot be combined")
    if args.parity and args.nnue:
        parser.error("--parity and --nnue cannot be combined")
    features = ("coach3-corrhist,coach3-king-safety" if corrhist else "coach2-search") + (",pext" if args.pext else "")
    stem = "pgo-corrhist" if corrhist else "pgo"
    extra_env: dict[str, str] = {}
    net_record = None
    if args.nnue:
        net = Path(args.nnue).resolve()
        if not net.is_file():
            parser.error(f"--nnue: {net} not found")
        features += ",coach4-nnue-embed"
        stem = "pgo-nnue"
        extra_env["COACH4_EVALFILE"] = str(net)
        net_record = {"path": str(net), "sha256": hashlib.sha256(net.read_bytes()).hexdigest()}
    tool = profdata_tool()
    base = target_root()
    raw_dir = base / f"{stem}-profiles"
    shutil.rmtree(raw_dir, ignore_errors=True)
    raw_dir.mkdir(parents=True)
    cpu = f"-C target-cpu={args.cpu}"
    instrumented = build(base / f"{stem}-generate", f"-C profile-generate={raw_dir} {cpu}", features, extra_env)
    # KingSafety alternates only without a net: with one loaded it is skipped.
    train(instrumented, args.depth, king_safety=corrhist and not args.nnue)
    raw = sorted(raw_dir.glob("*.profraw"))
    if not raw:
        sys.exit("training wrote no profiles")
    merged = base / f"{stem}-merged.profdata"
    run([tool, "merge", "-o", str(merged), *map(str, raw)])
    final = build(base / f"{stem}-use", f"-C profile-use={merged} {cpu}", features, extra_env)
    record = {
        "cpu": args.cpu, "pext": args.pext, "features": features, "trainingDepth": args.depth,
        "profiles": len(raw), "net": net_record,
        "binaries": {name: {"path": str(path), "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}
                     for name, path in final.items()},
    }
    (base / f"{stem}-build.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(record, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
