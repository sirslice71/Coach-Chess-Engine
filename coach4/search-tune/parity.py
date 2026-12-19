"""No games. Checks that the re-tune build (feature coach4-tune) at its
default settings plays exactly like coach4/nnue:

1. The search lab's fixed-depth, clock and virtual-clock packs, and UCI
   command streams replayed on a virtual clock (0.1 ms per node), with no net
   and with the repository's hand-made test net, give byte-identical output
   for the base build and the re-tune build (Tune_* options at defaults).
2. The re-tune build lists every Tune_ option, and setting each to its
   default changes nothing.
3. Through the real coach2-uci binary, a Tune_ option takes effect: a
   changed LMR divisor changes the node count of a fixed-depth search, and
   the default set explicitly does not (Tune_ values are per thread, so this
   would catch a search moved to another thread).

Usage, from the repository root: python coach4/search-tune/parity.py [BASE]
(BASE defaults to origin/coach4/nnue). Writes search-tune-results/.
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path.cwd()
OUT = ROOT / "search-tune-results"
OUT.mkdir(exist_ok=True)
HERE = Path(__file__).resolve().parent
FEATURES = "coach3-corrhist,coach4-nnue,coach3-king-safety"
EXE = ".exe" if sys.platform == "win32" else ""


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, **kw)


def build(crate: Path, label: str, features: str):
    target = ROOT / ".search-tune-target" / label
    run(["cargo", "build", "--release", "--locked", "--bin", "coach2-search-lab",
         "--features", features, "--target-dir", str(target)], cwd=crate)
    driver = target / "virtual-driver"
    (driver / "src").mkdir(parents=True, exist_ok=True)
    (driver / "Cargo.toml").write_text(
        '[package]\nname="coach4-tune-virtual"\nversion="0.1.0"\nedition="2021"\n'
        '[dependencies]\ncoach-engine={path=' + json.dumps(str(crate.resolve()))
        + ', features=' + json.dumps(features.split(",")) + '}\n'
        '[profile.release]\nopt-level=3\n')
    (driver / "src" / "main.rs").write_bytes((HERE / "uci_virtual.rs").read_bytes())
    lock = crate / "Cargo.lock"
    if lock.exists():
        (driver / "Cargo.lock").write_bytes(lock.read_bytes())
    run(["cargo", "build", "--release", "--manifest-path", str(driver / "Cargo.toml"),
         "--target-dir", str(target / "virtual-target")])
    return {"lab": target / "release" / ("coach2-search-lab" + EXE),
            "virtual": target / "virtual-target" / "release" / ("coach4-tune-virtual" + EXE)}


def observe(exe, payload: bytes, args=(), env_extra=None):
    env = dict(os.environ)
    env.update(env_extra or {})
    return run([str(exe), *args], input=payload, capture_output=True, env=env, timeout=3600).stdout


def side_and_move(fen: str, moves: list[str]):
    if fen == "startpos":
        white, full = True, 1
    else:
        f = fen.split()
        white, full = f[1] == "w", int(f[5])
    for _ in moves:
        if not white:
            full += 1
        white = not white
    return white, full


def timed_stream():
    """Each search job in three clock situations, each in its own session."""
    rows, meta = [], {}
    for line in (ROOT / "coach3/reference-inputs/coach2-search-jobs.tsv").read_text().splitlines():
        if not line.strip():
            continue
        ident, fen, moves, _depth = line.split("\t")
        mv = moves.split()
        white, full = side_and_move(fen, mv)
        pos = ("position startpos" if fen == "startpos" else "position fen " + fen) + (
            " moves " + moves if mv else "")
        for kind, own, other in (("lead", 30000, 20000), ("even", 20000, 20000), ("behind", 20000, 30000)):
            w, b = (own, other) if white else (other, own)
            sid = f"{ident}.{kind}"
            rows.append(f"{sid}\t{sid}.pos\t{pos}")
            rows.append(f"{sid}\t{sid}.go\tgo wtime {w} btime {b} winc 300 binc 300")
            meta[f"{sid}.go"] = {"kind": kind, "fullmove": full, "eligible": kind == "lead" and full >= 13}
    return ("\n".join(rows) + "\n").encode(), meta


def script_stream():
    lines = []
    for line in (ROOT / "coach3/reference-inputs/coach2-uci-script.tsv").read_text().splitlines():
        if line.strip():
            s, ident, _mode, cmd = line.split("\t", 3)
            lines.append(f"{s}\t{ident}\t{cmd}")
    return ("\n".join(lines) + "\n").encode()


def rows_of(data: bytes):
    out, cur = {}, None
    for line in data.decode().splitlines():
        if line.startswith("ROW "):
            _, ident, _n = line.split(" ", 2)
            cur = ident
            out[cur] = []
        elif cur is not None:
            out[cur].append(line)
    return out


def main():
    base_ref = sys.argv[1] if len(sys.argv) > 1 else "origin/coach4/nnue"
    base_dir = ROOT / ".nnue-base"
    if not base_dir.exists():
        run(["git", "worktree", "add", "--detach", str(base_dir), base_ref])
    else:
        run(["git", "-C", str(base_dir), "checkout", "--detach", base_ref])
    base_sha = run(["git", "-C", str(base_dir), "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    head_sha = run(["git", "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    a = build(base_dir / "coach3", "base", FEATURES)
    b = build(ROOT / "coach3", "branch", FEATURES + ",coach4-tune")

    nets_dir = OUT / "nets"
    nets_dir.mkdir(exist_ok=True)
    hand = nets_dir / "handmade.bin"
    run([sys.executable, str(ROOT / "coach4/tools/make_test_net.py"), str(hand)])

    report = {"base": base_sha, "branch": head_sha, "features": FEATURES, "off": []}
    ok = True
    # 1. Search lab packs.
    for name, args in (("coach2-search-jobs.tsv", ()), ("coach2-clock-jobs.tsv", ("--clock",)),
                       ("coach2-vclock-jobs.tsv", ("--vclock",))):
        payload = (ROOT / "coach3/reference-inputs" / name).read_bytes()
        left, right = observe(a["lab"], payload, args), observe(b["lab"], payload, args)
        same = left == right
        ok &= same
        report["off"].append({"pack": "lab " + name, "identical": same, "lines": len(right.splitlines())})
        print(f"off lab {name}: {'identical' if same else 'DIFFERENT'}", flush=True)

    # 2. Virtual-clock UCI streams, option off, three evaluations.
    timed, meta = timed_stream()
    setups = {"no net": "", "handmade net": f"setoption name EvalFile value {hand}"}
    for label, setup in setups.items():
        for sname, payload in (("uci script", script_stream()), ("timed", timed)):
            env = {"COACH4_SETUP": setup}
            left, right = observe(a["virtual"], payload, env_extra=env), observe(b["virtual"], payload, env_extra=env)
            same = left == right
            ok &= same
            (OUT / f"off-{label.replace(' ', '_')}-{sname.replace(' ', '_')}.txt").write_bytes(right)
            report["off"].append({"pack": f"virtual {sname}, {label}", "identical": same})
            print(f"off virtual {sname}, {label}: {'identical' if same else 'DIFFERENT'}", flush=True)

    # 3. Every Tune_ option set explicitly to its default changes nothing.
    import re
    tune_rs = (ROOT / "coach3/src/coach2_search/tune.rs").read_text()
    PARAMS = re.findall(r'\("([A-Z0-9_]+)", (-?\d+), (-?\d+), (-?\d+), [\d.]+\)', tune_rs)
    assert len(PARAMS) == 17, PARAMS
    explicit = "|".join(f"setoption name Tune_{n} value {d}" for n, d, *_ in PARAMS)
    for label, setup in setups.items():
        env_a = {"COACH4_SETUP": setup}
        env_b = {"COACH4_SETUP": "|".join(x for x in (setup, explicit) if x)}
        left, right = observe(a["virtual"], timed, env_extra=env_a), observe(b["virtual"], timed, env_extra=env_b)
        same = left == right
        ok &= same
        report["off"].append({"pack": f"virtual timed, {label}, Tune_ defaults set", "identical": same})
        print(f"explicit defaults, timed, {label}: {'identical' if same else 'DIFFERENT'}", flush=True)

    # 4. The real binary: a Tune_ option changes a fixed-depth search.
    target = ROOT / ".search-tune-target" / "branch-uci"
    run(["cargo", "build", "--release", "--locked", "--bin", "coach2-uci",
         "--features", FEATURES + ",coach4-tune", "--target-dir", str(target)], cwd=ROOT / "coach3")
    uci = target / "release" / ("coach2-uci" + EXE)

    def nodes(setopts):
        cmds = ("uci\nsetoption name Hash value 16\n" + "".join(f"setoption name {o}\n" for o in setopts)
                + "isready\nposition startpos moves e2e4 e7e5 g1f3 b8c6 f1b5\ngo depth 10\nquit\n")
        out = run([str(uci)], input=cmds.encode(), capture_output=True, timeout=600).stdout.decode()
        found = re.findall(r"info depth 10 .*?nodes (\d+)", out)
        assert found and "bestmove" in out, out[-2000:]
        return int(found[-1])

    plain = nodes([])
    explicit_default = nodes(["Tune_LMR_DIV_X100 value 225"])
    changed = nodes(["Tune_LMR_DIV_X100 value 150"])
    probe_ok = plain == explicit_default and changed != plain
    ok &= probe_ok
    report["realBinaryProbe"] = {"defaultNodes": plain, "explicitDefaultNodes": explicit_default,
                                 "lmrDiv150Nodes": changed, "ok": probe_ok}
    print(f"real coach2-uci: depth 10 nodes {plain} at defaults, {explicit_default} with the default set, "
          f"{changed} with Tune_LMR_DIV_X100 150: {'ok' if probe_ok else 'FAILED'}", flush=True)

    report["allOk"] = bool(ok)
    (OUT / "parity.json").write_text(json.dumps(report, indent=2) + "\n")
    print("SEARCH_TUNE_PARITY " + json.dumps(report), flush=True)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
