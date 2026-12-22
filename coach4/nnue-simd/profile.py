"""CI DIAGNOSTIC ONLY: x86-64-v3 plus debug/frame pointers and eval counters.
User match launchers build generically with RUSTFLAGS unset. No games here.
"""
import argparse
import hashlib
import json
import os
import re
import signal
import subprocess
import time
from collections import Counter
from pathlib import Path

import verify


def category(symbol):
    symbol = symbol.replace(">::", "::").replace("<", "")
    if any(s in symbol for s in ("screlu_dot", "::dot", "Network::evaluate")):
        return "NNUE forward"
    if any(s in symbol for s in ("NnueStack::", "Network::update", "Network::refresh",
                                "Network::sub", "Network::add", "avx2::update",
                                "Backend::update", "avx2::inplace", "Backend::inplace")):
        return "NNUE accumulator"
    if any(s in symbol for s in ("cozy_chess::board::movegen", "cozy_chess::moves",
                                "Board::generate_moves", "Pos::legal_", "Pos::has_legal_move",
                                "Pos::captures_and_quiet_candidates")):
        return "move generation"
    if "coach2_search::tt::" in symbol:
        return "TT"
    if any(s in symbol for s in ("coach2_search::ordering::", "coach2_search::see::",
                                "coach2_search::picker::")):
        return "move ordering (including SEE)"
    return None


def summarize_stacks(text):
    # perf script's first line contains period/event; subsequent indented
    # lines are leaf-to-root frames, including DWARF inline expansions.
    leaf, groups = Counter(), Counter()
    total = samples = 0
    stacks = re.split(r"\n(?=\s*\S+\s+\d+/\d+\s+\d+\.\d+:)", text.strip())
    for block in stacks:
        lines = block.splitlines()
        if not lines:
            continue
        match = re.search(r"\s(\d+)\s+cpu-clock[^:]*:", lines[0])
        if not match:
            continue
        period = int(match[1])
        frames = []
        for line in lines[1:]:
            m = re.match(r"\s+[0-9a-f]+\s+(.+?)\s+\([^)]*\)\s*$", line)
            if m:
                frames.append(re.sub(r"\+0x[0-9a-f]+$", "", m[1]))
        symbol = frames[0] if frames else "[unresolved]"
        leaf[symbol] += period
        group = next((c for f in frames if (c := category(f))), "other/unresolved")
        groups[group] += period
        total += period
        samples += 1
    if not total:
        raise RuntimeError("No CPU-clock samples parsed; inspect perf-script.txt")
    row = lambda k, v: dict(name=k, percent=100*v/total, sampledNanoseconds=v)
    return dict(samples=samples, sampledNanoseconds=total,
                top10=[row(k, v) for k, v in leaf.most_common(10)],
                categories=[row(k, groups[k]) for k in (
                    "NNUE accumulator", "NNUE forward", "move generation", "TT",
                    "move ordering (including SEE)", "other/unresolved")])


def summarize(text):
    # perf report accounts for every sampled IP, even when a DWARF callchain
    # cannot be unwound. Exact periods avoid rounding percentage totals.
    leaf, groups = Counter(), Counter()
    total = samples = 0
    for line in text.splitlines():
        fields = line.strip().split(";")
        # Newer perf appends an IPC coverage column even with explicit -F.
        if len(fields)<4 or not re.fullmatch(r"[0-9.]+%?",fields[0].strip()):
            continue
        period, count = int(fields[1]), int(fields[2])
        symbol = re.sub(r"^\[.\]\s*", "", fields[3].strip())
        leaf[symbol] += period
        groups[category(symbol) or "other/unresolved"] += period
        total += period
        samples += count
    if not total:
        raise RuntimeError("No CPU-clock samples parsed; inspect perf-self.csv")
    row = lambda k, v: dict(name=k, percent=100*v/total, sampledNanoseconds=v)
    return dict(samples=samples, sampledNanoseconds=total,
                unresolvedPercent=100*sum(v for k,v in leaf.items()
                                         if "[unknown]" in k or k=="[unresolved]")/total,
                top10=[row(k,v) for k,v in leaf.most_common(10)],
                categories=[row(k,groups[k]) for k in (
                    "NNUE accumulator", "NNUE forward", "move generation", "TT",
                    "move ordering (including SEE)", "other/unresolved")])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--perf", required=True)
    args = parser.parse_args()
    out = verify.ROOT/"nnue-perf-results"
    out.mkdir(exist_ok=True)
    verify.OUT = out
    net = verify.net_file()
    env = {**os.environ, "RUSTFLAGS":
           "-C target-cpu=x86-64-v3 -C debuginfo=2 -C force-frame-pointers=yes"}
    variants = {
        "before": (verify.ROOT/".simd-before/coach3", "coach4-nnue-profile"),
        "forward": (verify.ROOT/"coach3", "coach4-nnue-profile,coach4-see-reference"),
        "avx2": (verify.ROOT/"coach3", "coach4-nnue-profile"),
    }
    binaries = {}
    for stage,(crate,features) in variants.items():
        target = out/("target-"+stage)
        verify.call(["cargo","build","--release","--locked","--features",features,
            "--manifest-path",crate/"Cargo.toml","--bin","coach2-uci","--target-dir",target],
            env=env,timeout=1200)
        binaries[stage] = target/"release/coach2-uci"
    reports = []
    for mode in ("before","before-lazy","forward","forward-lazy","avx2","avx2-lazy"):
        stage=mode.removesuffix("-lazy")
        exe=binaries[stage]
        folder = out/mode
        folder.mkdir(exist_ok=True)
        engine = verify.Engine(exe, mode, net)
        perf = None
        try:
            engine.send("ucinewgame")
            engine.send("position startpos")
            engine.send("isready")
            engine.until("readyok")
            engine.send("nnueprofile reset")
            engine.until("info string nnueprofile evals ")
            with (folder/"perf-record.log").open("w") as log:
                cmd = [args.perf, "record", "-e", "cpu-clock:u", "-F", "499",
                       "--call-graph", "dwarf,16384", "-p", str(engine.p.pid),
                       "-o", str(folder/"perf.data")]
                perf = subprocess.Popen(cmd, stdout=log, stderr=log, start_new_session=True)
                time.sleep(0.8)
                if perf.poll() is not None:
                    raise RuntimeError("perf could not attach; see perf-record.log")
                start = time.monotonic()
                engine.send("go movetime 10000")
                response = engine.until("bestmove ")
                elapsed = time.monotonic()-start
                os.killpg(perf.pid, signal.SIGINT)
                perf.wait(timeout=30)
            if perf.returncode not in (0, -signal.SIGINT, 130):
                raise RuntimeError(f"perf record failed: {perf.returncode}")
            engine.send("nnueprofile")
            evals = int(engine.until("info string nnueprofile evals ")[-1].split()[-1])
            assert evals>0, "Profile did not count any actual NNUE evaluations"
            script = verify.call([args.perf, "script", "--demangle", "--inline",
                                  "-i", folder/"perf.data",
                                  "-F", "comm,pid,tid,time,event,period,ip,sym,dso"], text=True).stdout
            (folder/"perf-script.txt").write_text(script)
            report = verify.call([args.perf, "report", "--stdio", "--no-children", "--inline",
                                  "-i", folder/"perf.data", "--percent-limit", "0.1"], text=True).stdout
            (folder/"perf-report.txt").write_text(report)
            self_report = verify.call([args.perf, "report", "--stdio", "--no-children", "--inline",
                                       "-i", folder/"perf.data", "--percent-limit", "0",
                                       "--sort", "symbol", "--call-graph", "none",
                                       "-t", ";", "-F", "overhead,period,sample,symbol"], text=True)
            (folder/"perf-self.csv").write_text(self_report.stdout)
            (folder/"perf-self.log").write_text(self_report.stderr)
            parsed = summarize(self_report.stdout)
            assert parsed["samples"]>=1000, "Too few samples; incomplete perf decoding"
            assert parsed["unresolvedPercent"]<10, "Unresolved leaf symbols"
            for row in parsed["top10"]+parsed["categories"]:
                row["sampledNanosecondsPerEval"] = row["sampledNanoseconds"]/evals
            measured = dict(mode=mode, seconds=elapsed, uci=response,
                            evals=evals, sampledNanosecondsPerEval=parsed["sampledNanoseconds"]/evals,
                            recordCommand=cmd, **parsed)
            print(f"PERF_ABSOLUTE mode={mode} evals={evals} sampled_ns={parsed['sampledNanoseconds']}",flush=True)
            for row in parsed["categories"]:
                print(f"  {row['name']}: {row['percent']:.3f}% sampled_ns={row['sampledNanoseconds']} ns_per_eval={row['sampledNanosecondsPerEval']:.3f}",flush=True)
            reports.append(measured)
            print("PERF_PROFILE "+json.dumps(measured), flush=True)
        finally:
            if perf is not None and perf.poll() is None:
                os.killpg(perf.pid, signal.SIGINT)
                perf.wait(timeout=30)
            engine.close()
    result = dict(head=os.environ.get("GITHUB_SHA"),
                  beforeCommit="06ee4c7cc4b91e3ac2a0052c3c17d15024f27090",
                  binaries={stage:dict(sha256=hashlib.sha256(exe.read_bytes()).hexdigest(),
                    features=variants[stage][1]) for stage,exe in binaries.items()},
                  flags=env["RUSTFLAGS"], netSHA256=verify.NET_SHA,
                  perfVersion=verify.call([args.perf, "--version"], text=True).stdout.strip(),
                  cpu=verify.call(["lscpu"], text=True).stdout, profiles=reports,
                  method="499Hz user CPU-clock; exact sampled periods and actual NNUE forward-call counts (not cache hits). Thread-local counters exist only in the profiling feature, not production or speed builds. Each row includes sampled nanoseconds and nanoseconds/eval. Self/leaf categories are exclusive; inlined TT/order work under search remains other. Setup/quit excluded. DWARF stacks saved separately. Profiling flags differ from uninstrumented speed runs.")
    (out/"profile.json").write_text(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
