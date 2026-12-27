"""No games. Checks for the clock-lead port on Coach 4.0 (option
ClockLeadExtension; default off on the clock-lead branch, on by default in
coach4/nnue since Dec 20, so "off" below always sets it to false):

1. off: with the option off, the branch gives byte-identical output to the
   coach4/nnue base it came from, for the search lab's fixed-depth, clock and
   virtual-clock packs and for UCI command streams replayed on a virtual clock
   (0.1 ms per node), with no net and with the repository's hand-made test
   net. (Random nets are left out: the virtual clock counts only full nodes,
   and their huge quiescence searches make timed runs very slow.)
2. on: with the option on, a search changes only where the gate allows it
   (our clock ahead by at least 1 s and 20% of ours, at least 5 s left, move
   13 or later, a timed go); every other search is byte-identical.

Usage, from the repository root: python coach4/clock-lead/parity.py [BASE]
(BASE defaults to origin/coach4/nnue). Writes clock-lead-results/.
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path.cwd()
OUT = ROOT / "clock-lead-results"
OUT.mkdir(exist_ok=True)
HERE = Path(__file__).resolve().parent
FEATURES = "coach3-corrhist,coach4-nnue,coach3-king-safety"
EXE = ".exe" if sys.platform == "win32" else ""


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, **kw)


def build(crate: Path, label: str):
    target = ROOT / ".clock-lead-target" / label
    run(["cargo", "build", "--release", "--locked", "--bin", "coach2-search-lab",
         "--features", FEATURES, "--target-dir", str(target)], cwd=crate)
    driver = target / "virtual-driver"
    (driver / "src").mkdir(parents=True, exist_ok=True)
    (driver / "Cargo.toml").write_text(
        '[package]\nname="coach4-clock-virtual"\nversion="0.1.0"\nedition="2021"\n'
        '[dependencies]\ncoach-engine={path=' + json.dumps(str(crate.resolve()))
        + ', features=' + json.dumps(FEATURES.split(",")) + '}\n'
        '[profile.release]\nopt-level=3\n')
    (driver / "src" / "main.rs").write_bytes((HERE / "uci_virtual.rs").read_bytes())
    lock = crate / "Cargo.lock"
    if lock.exists():
        (driver / "Cargo.lock").write_bytes(lock.read_bytes())
    run(["cargo", "build", "--release", "--manifest-path", str(driver / "Cargo.toml"),
         "--target-dir", str(target / "virtual-target")])
    return {"lab": target / "release" / ("coach2-search-lab" + EXE),
            "virtual": target / "virtual-target" / "release" / ("coach4-clock-virtual" + EXE)}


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


# Options added to coach4/nnue after the pinned base (NNUELazy, merged Dec 27
# with the speed work) change only the option list that "uci" prints; the
# comparison leaves those lines out, and with them the row lengths.
NEW_OPTIONS = (b"option name NNUELazy ", b"option name Threads ", b"option name Ponder ")


def uci_lines(data: bytes):
    out = []
    for line in data.splitlines():
        if line.startswith(NEW_OPTIONS):
            continue
        if line.startswith(b"ROW "):
            line = b" ".join(line.split(b" ")[:2])
        out.append(line)
    return out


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
    a, b = build(base_dir / "coach3", "base"), build(ROOT / "coach3", "branch")

    nets_dir = OUT / "nets"
    nets_dir.mkdir(exist_ok=True)
    hand = nets_dir / "handmade.bin"
    run([sys.executable, str(ROOT / "coach4/tools/make_test_net.py"), str(hand)])

    report = {"base": base_sha, "branch": head_sha, "features": FEATURES, "off": [], "on": []}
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
            # The branch gets the option set off by name (the base has no such option).
            off = {"COACH4_SETUP": "|".join(x for x in (setup, "setoption name ClockLeadExtension value false") if x)}
            left, right = observe(a["virtual"], payload, env_extra=env), observe(b["virtual"], payload, env_extra=off)
            same = uci_lines(left) == uci_lines(right)
            ok &= same
            (OUT / f"off-{label.replace(' ', '_')}-{sname.replace(' ', '_')}.txt").write_bytes(right)
            report["off"].append({"pack": f"virtual {sname}, {label}", "identical": same})
            print(f"off virtual {sname}, {label}: {'identical' if same else 'DIFFERENT'}", flush=True)

    # 3. Option on (with telemetry) against off (with telemetry), timed stream.
    for label, setup in setups.items():
        off_env = {"COACH4_SETUP": "|".join(x for x in (setup, "setoption name Telemetry value true",
                                                         "setoption name ClockLeadExtension value false") if x)}
        on_env = {"COACH4_SETUP": "|".join(x for x in (setup, "setoption name Telemetry value true",
                                                        "setoption name ClockLeadExtension value true") if x)}
        off_rows = rows_of(observe(b["virtual"], timed, env_extra=off_env))
        on_rows = rows_of(observe(b["virtual"], timed, env_extra=on_env))
        changed, extended, bad = [], 0, []
        for ident, m in meta.items():
            on_lines = [l for l in on_rows[ident] if not l.startswith("info string clocklead")]
            ext = [l for l in on_rows[ident] if l.startswith("info string clocklead")]
            n_ext = int(ext[0].split()[4]) if ext else 0
            extended += n_ext
            if on_lines != off_rows[ident]:
                changed.append(ident)
                if not m["eligible"]:
                    bad.append(ident)
            if n_ext and not m["eligible"]:
                bad.append(ident)
        # The option must also do something: at least one eligible search
        # extended and changed (a gate that never opens passes the check above).
        acted = extended > 0 and len(changed) > 0
        ok &= not bad and acted
        eligible = sum(1 for m in meta.values() if m["eligible"])
        report["on"].append({"evaluation": label, "searches": len(meta), "eligible": eligible,
                             "changed": len(changed), "extensions": extended, "changedOutsideGate": bad,
                             "acted": acted})
        print(f"on {label}: {len(meta)} searches, {eligible} eligible, {len(changed)} changed, "
              f"{extended} extensions, {len(bad)} outside the gate"
              f"{'' if acted else ', OPTION NEVER ACTED'}", flush=True)

    report["allOk"] = bool(ok)
    (OUT / "parity.json").write_text(json.dumps(report, indent=2) + "\n")
    print("CLOCK_LEAD_PARITY " + json.dumps(report), flush=True)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
