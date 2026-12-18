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
2026-12-17 after it passed the 1,500-game pack). Its stages use
target/pgo-corrhist-*, and its outputs are not expected to match the parity
references. --parity builds the plain Coach 2 port instead (target/pgo-*),
which CI checks against every strict parity gate. --corrhist is still accepted
and means the default.

--corrhist-nonpawn adds per-colour non-pawn correction to pawn correction
(feature corrhist-nonpawn, target/pgo-corrhist-nonpawn-*). That binary offers the
NonPawnCorrHist UCI option, off by default; with it off it plays exactly like
the pawn-only match engine. PGO training alternates the option on and off.

Needs the llvm-profdata that matches rustc: `rustup component add llvm-tools-preview`
(or set LLVM_PROFDATA).

Usage: python scripts/build_pgo.py [--cpu x86-64-v2|x86-64-v3|native] [--pext] [--parity] [--corrhist-nonpawn] [--depth N]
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


def build(target_dir: Path, rustflags: str, features: str) -> dict[str, Path]:
    env = {**os.environ, "RUSTFLAGS": (os.environ.get("RUSTFLAGS", "") + " " + rustflags).strip()}
    command = ["cargo", "build", "--release", "--locked", "--features", features, "--target-dir", str(target_dir)]
    for name in BINS:
        command += ["--bin", name]
    run(command, cwd=ROOT, env=env)
    return {name: target_dir / "release" / (name + EXE) for name in BINS}


def uci_training(depth: int, nonpawn: bool = False) -> bytes:
    lines = ["uci", "setoption name OpeningVariety value false", "isready"]
    openings = [raw for raw in (ROOT / "reference-inputs/coach2-comparison-openings.tsv").read_text(encoding="utf-8").splitlines() if raw.strip()]
    for number, raw in enumerate(openings):
        moves = raw.split("\t")[1].strip()
        if nonpawn:
            # Profile both settings so neither side of the pack is favoured.
            lines.append(f"setoption name NonPawnCorrHist value {'true' if number % 2 == 0 else 'false'}")
        lines += ["ucinewgame", f"position startpos moves {moves}", f"go depth {depth}", "isready"]
    lines.append("quit")
    return ("\n".join(lines) + "\n").encode("utf-8")


def train(bins: dict[str, Path], depth: int, nonpawn: bool = False) -> None:
    jobs = (ROOT / "reference-inputs/coach2-search-jobs.tsv").read_bytes()
    run([str(bins["coach2-search-lab"])], input=jobs, capture_output=True, timeout=3600)
    done = run([str(bins["coach2-uci"])], input=uci_training(depth, nonpawn), capture_output=True, timeout=3600)
    answers = sum(line.startswith(b"bestmove ") for line in done.stdout.splitlines())
    if answers != 24:
        sys.exit(f"training run answered {answers} of 24 searches")


def build_configuration(corrhist: bool, nonpawn: bool, pext: bool) -> tuple[str, str]:
    if nonpawn:
        feature, stem = "corrhist-nonpawn", "pgo-corrhist-nonpawn"
    elif corrhist:
        feature, stem = "coach3-corrhist", "pgo-corrhist"
    else:
        feature, stem = "coach2-search", "pgo"
    return feature + (",pext" if pext else ""), stem


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--cpu", choices=LEVELS, default="x86-64-v2")
    parser.add_argument("--pext", action="store_true")
    parser.add_argument("--parity", action="store_true",
                        help="build the plain Coach 2 port for the parity gates (no correction history)")
    parser.add_argument("--corrhist", action="store_true",
                        help="the match engine with correction history (the default)")
    parser.add_argument("--corrhist-nonpawn", action="store_true",
                        help="add non-pawn correction to pawn correction (NonPawnCorrHist option, off by default)")
    parser.add_argument("--depth", type=int, default=9, help="UCI training search depth")
    args = parser.parse_args()
    if args.pext and args.cpu == "x86-64-v2":
        parser.error("--pext needs --cpu x86-64-v3 or native")
    if platform.machine().lower() not in ("x86_64", "amd64"):
        parser.error("these CPU levels are for x86-64 machines")
    corrhist = not args.parity
    if args.parity and (args.corrhist or args.corrhist_nonpawn):
        parser.error("--parity cannot be combined with --corrhist or --corrhist-nonpawn")
    nonpawn = args.corrhist_nonpawn
    features, stem = build_configuration(corrhist, nonpawn, args.pext)
    tool = profdata_tool()
    base = target_root()
    raw_dir = base / f"{stem}-profiles"
    shutil.rmtree(raw_dir, ignore_errors=True)
    raw_dir.mkdir(parents=True)
    cpu = f"-C target-cpu={args.cpu}"
    instrumented = build(base / f"{stem}-generate", f"-C profile-generate={raw_dir} {cpu}", features)
    train(instrumented, args.depth, nonpawn=nonpawn)
    raw = sorted(raw_dir.glob("*.profraw"))
    if not raw:
        sys.exit("training wrote no profiles")
    merged = base / f"{stem}-merged.profdata"
    run([tool, "merge", "-o", str(merged), *map(str, raw)])
    final = build(base / f"{stem}-use", f"-C profile-use={merged} {cpu}", features)
    record = {
        "cpu": args.cpu, "pext": args.pext, "features": features, "trainingDepth": args.depth,
        "profiles": len(raw),
        "binaries": {name: {"path": str(path), "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}
                     for name, path in final.items()},
    }
    (base / f"{stem}-build.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(record, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
