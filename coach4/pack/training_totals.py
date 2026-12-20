"""Coach 4.0 training totals: how many positions each net was trained on.

Reads the trainer's checkpoint folders (coach4\\trainer\\checkpoints\\<id>-<N>)
and writes coach4\\pack\\history\\TRAINING-TOTALS.csv and TRAINING-TOTALS.txt,
then prints the totals. Nothing is guessed: what cannot be read is marked.

Two different counts, kept apart:
- positions processed: training steps x batch size. One superbatch is
  6,104 batches of 16,384 positions = 100,007,936 positions. A net trained for
  N superbatches processed N x 100,007,936 positions (the data files are read
  several times over, so this is not the number of different positions).
- source positions: positions in the data files that pass the trainer's
  filter, counted once per file with `coach4-trainer count` (--count-data;
  a few minutes per file, cached in history\\data-counts.json), and how many
  of those are DIFFERENT positions (same pieces, side to move, castling and
  en passant). That is a HyperLogLog estimate (+/- about 0.4%), because an
  exact count of billions of positions does not fit in memory. Each file's
  estimator is saved (history\\hll-<file>.bin), so the different positions
  of several files together (a net's data, or all files) are estimated
  without reading the files again.

Every net is trained from scratch, so a net's lineage is the net itself:
the best net's total is its own training, and earlier nets add to the
all-nets total only.

Which data a net used, in order of trust: the training-data.txt the overnight
queue writes into the final checkpoint (since Dec 20); a net line for that id
in a queue file; otherwise the DATA default in settings.cmd, marked
"assumed".

Usage, from anywhere:
  python coach4\\pack\\training_totals.py [--count-data] [--quiet]
"""
import argparse
import csv
import datetime as dt
import hashlib
import json
import os
import re
import subprocess
import sys
from math import log
from pathlib import Path

BATCH_SIZE = 16_384
BATCHES_PER_SUPERBATCH = 6_104
PER_SUPERBATCH = BATCH_SIZE * BATCHES_PER_SUPERBATCH  # 100,007,936

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
TRAINER = REPO / "coach4" / "trainer"
KNOWN_SHA = {  # coach3/THIRD_PARTY_NOTICES.md
    "test80-2024-01-jan-2tb7p.min-v2.v6.binpack": "8278a51bfb9de55d64b59b025fae99f75cc4aa311fe7e1fd17a6c5bf66c1d7d3",
    "test80-2024-02-feb-2tb7p.min-v2.v6.binpack": "34170e4af1f66c0302888a9d1b45774c842a574d2cda88b660aa96674fd022a7",
}


def base(p: str) -> str:
    """File name from a Windows or Unix path string."""
    return re.split(r"[\\/]", p.strip())[-1]


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def settings_data(settings: Path):
    if settings.is_file():
        for line in settings.read_text(errors="replace").splitlines():
            m = re.match(r'\s*set\s+"DATA=(.*)"\s*$', line, re.I)
            if m:
                return m.group(1).strip()
    return None


def queue_data(queue_files, default):
    """Net id -> data string, from every queue file (later files win)."""
    found = {}
    for q in queue_files:
        if not q.is_file():
            continue
        for raw in q.read_text(errors="replace").splitlines():
            line = raw.strip()
            commented = line.startswith("#")
            line = line.lstrip("#").strip()
            parts = line.split()
            if len(parts) < 6 or parts[0] != "net":
                continue
            data = parts[6] if len(parts) >= 7 and parts[6] != "default" else default
            # A commented-out line only says what the net would have used.
            if parts[1] not in found or not commented:
                found[parts[1]] = (data, "queue file" + (" (commented line)" if commented else ""))
    return found


def checkpoints(root: Path):
    """Net id -> (highest superbatch folder, N)."""
    best = {}
    if not root.is_dir():
        return best
    for d in root.iterdir():
        m = re.fullmatch(r"(.+)-(\d+)", d.name)
        if not (d.is_dir() and m and (d / "quantised.bin").is_file()):
            continue
        ident, n = m.group(1), int(m.group(2))
        if ident not in best or n > best[ident][1]:
            best[ident] = (d, n)
    return best


def best_net_sha(pack: Path):
    f = pack / "BEST_NET.txt"
    if not f.is_file():
        return None, None
    lines = [l.strip().strip('"') for l in f.read_text(errors="replace").splitlines() if l.strip()]
    for l in lines:
        m = re.match(r"SHA-256:\s*([0-9a-fA-F]{64})", l)
        if m:
            return m.group(1).lower(), lines[0]
    p = Path(lines[0]) if lines else None
    return (sha(p), lines[0]) if p and p.is_file() else (None, lines[0] if lines else None)


HLL_ERROR = 1.04 / 256  # 2^16 registers, as in coach4-trainer count


def hll_estimate(registers: bytes) -> float:
    """The same estimate as the trainer's (with the small-range correction)."""
    m = len(registers)
    alpha = 0.7213 / (1 + 1.079 / m)
    raw = alpha * m * m / sum(2.0 ** -r for r in registers)
    zeros = registers.count(0)
    return m * log(m / zeros) if raw <= 2.5 * m and zeros else raw


def hll_union(paths):
    regs = None
    for p in paths:
        data = Path(p).read_bytes()
        if len(data) != 1 << 16:
            raise ValueError(f"{p} is not a 65,536-register estimator")
        regs = data if regs is None else bytes(max(a, b) for a, b in zip(regs, data))
    return regs


def count_file(trainer_exe: Path, path: Path, cache: dict, history: Path):
    key = f"{path.name}|{path.stat().st_size}|{int(path.stat().st_mtime)}"
    hll = history / f"hll-{path.name}.bin"
    if key in cache and "unique_estimate" in cache[key] and hll.is_file():
        return cache[key]
    if not trainer_exe.is_file():
        raise SystemExit(f"{trainer_exe} not found: build the trainer first (trainer\\windows\\1-build.cmd)")
    print(f"Counting {path.name} (a few minutes) ...", flush=True)
    out = subprocess.run([str(trainer_exe), "count", str(path), "--hll-out", str(hll)], capture_output=True,
                         text=True, check=True).stdout
    m = re.search(r"positions: (\d+), kept by filter: (\d+)", out)
    u = re.search(r"different kept positions \(estimate[^)]*\): (\d+)", out)
    if not (m and u and hll.is_file()):
        raise SystemExit(f"could not read the count for {path}:\n{out}")
    cache[key] = {"file": path.name, "positions": int(m.group(1)), "kept_by_filter": int(m.group(2)),
                  "unique_estimate": int(u.group(1)), "hll": hll.name,
                  "counted": dt.datetime.now().strftime("%Y-%m-%d %H:%M")}
    return cache[key]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--trainer", default=str(TRAINER))
    ap.add_argument("--pack", default=str(HERE))
    ap.add_argument("--queue", action="append", default=None,
                    help="queue files to read data lines from (default: the repo's queue.txt and G:\\nnue-data\\queue-mine.txt)")
    ap.add_argument("--count-data", action="store_true", help="count the data files once (a few minutes each)")
    ap.add_argument("--quiet", action="store_true")
    a = ap.parse_args()

    trainer, pack = Path(a.trainer), Path(a.pack)
    history = pack / "history"
    history.mkdir(parents=True, exist_ok=True)
    default = settings_data(trainer / "windows" / "settings.cmd")
    queues = [Path(q) for q in a.queue] if a.queue else [trainer / "windows" / "queue.txt",
                                                         Path(r"G:\nnue-data\queue-mine.txt")]
    from_queue = queue_data(queues, default)
    best_sha, best_path = best_net_sha(pack)

    rows = []
    for ident, (folder, n) in sorted(checkpoints(trainer / "checkpoints").items(), key=lambda kv: kv[1][0].stat().st_mtime):
        q = folder / "quantised.bin"
        net_sha = sha(q)
        record = folder / "training-data.txt"
        if record.is_file():
            data, source = record.read_text(errors="replace").strip(), "recorded at training"
        elif ident in from_queue:
            data, source = from_queue[ident]
        elif default:
            data, source = default, "settings.cmd default (assumed)"
        else:
            data, source = "", "unknown"
        rows.append({
            "Net": ident, "Checkpoint": folder.name, "Superbatches": n,
            "PositionsProcessed": n * PER_SUPERBATCH,
            "HiddenFromFileSize": round(q.stat().st_size / (2 * (768 + 1 + 2))),
            "DataFiles": " + ".join(base(p) for p in data.split("+") if p.strip()) if data else "unknown",
            "DataSource": source, "NetSha12": net_sha[:12],
            "TrainedOn": dt.datetime.fromtimestamp(q.stat().st_mtime).strftime("%Y-%m-%d %H:%M"),
            "Best": "yes" if best_sha and net_sha == best_sha else "",
            "_paths": [p.strip() for p in data.split("+") if p.strip()] if data else [],
        })

    counts_file = history / "data-counts.json"
    cache = json.loads(counts_file.read_text()) if counts_file.is_file() else {}
    files = {}
    for r in rows:
        for p in r["_paths"]:
            files[base(p)] = Path(p)
    data_counts = {}
    for name, path in files.items():
        hit = next((v for k, v in cache.items() if k.startswith(name + "|")), None)
        if a.count_data and not path.is_file():
            print(f"Data file not found, not counted: {path}", flush=True)
        if a.count_data and path.is_file():
            exe = trainer / "target" / "release" / ("coach4-trainer" + (".exe" if os.name == "nt" else ""))
            hit = count_file(exe, path, cache, history)
        data_counts[name] = hit
    counts_file.write_text(json.dumps(cache, indent=2) + "\n")

    def union_estimate(names):
        hits = [data_counts.get(n) for n in names]
        if not names or not all(hits):
            return None
        return round(hll_estimate(hll_union(history / h["hll"] for h in hits)))

    for r in rows:
        names = [base(p) for p in r["_paths"]]
        hits = [data_counts.get(n) for n in names]
        r["SourcePositionsKept"] = sum(h["kept_by_filter"] for h in hits) if names and all(hits) else ""
        est = union_estimate(names)
        r["UniquePositionsEstimate"] = est if est is not None else ""

    fields = ["Net", "Checkpoint", "Superbatches", "PositionsProcessed", "SourcePositionsKept",
              "UniquePositionsEstimate", "HiddenFromFileSize", "DataFiles", "DataSource", "NetSha12", "TrainedOn",
              "Best"]
    with (history / "TRAINING-TOTALS.csv").open("w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=fields, extrasaction="ignore")
        w.writeheader()
        w.writerows(rows)

    best = [r for r in rows if r["Best"]]
    lines = [f"Coach 4.0 training totals ({dt.datetime.now().strftime('%Y-%m-%d %H:%M')})",
             f"One superbatch = {BATCHES_PER_SUPERBATCH:,} batches x {BATCH_SIZE:,} = {PER_SUPERBATCH:,} positions processed.", ""]
    for r in rows:
        lines.append(f"{'*' if r['Best'] else ' '} {r['Net']:<24} {r['Superbatches']:>4} sb  "
                     f"{r['PositionsProcessed']:>17,} positions  width {r['HiddenFromFileSize']}  "
                     f"data {r['DataFiles']} ({r['DataSource']})  net {r['NetSha12']}")
    lines.append("")
    if best:
        b = best[0]
        lines.append(f"Best net {b['Net']} (net-{b['NetSha12']}): trained from scratch on "
                     f"{b['PositionsProcessed']:,} positions processed ({b['DataFiles']}).")
        if b["UniquePositionsEstimate"] != "":
            lines.append(f"  Its data: {b['SourcePositionsKept']:,} positions pass the filter, about "
                         f"{b['UniquePositionsEstimate']:,} of them different (estimate, +/- {100 * HLL_ERROR:.1f}%).")
    else:
        lines.append(f"Best net: not among the checkpoints here (BEST_NET.txt: {best_path or 'missing'}).")
    lines.append(f"All {len(rows)} nets together: {sum(r['PositionsProcessed'] for r in rows):,} positions processed.")
    total_source = 0
    for name, c in sorted(data_counts.items()):
        if c:
            total_source += c["kept_by_filter"]
            lines.append(f"Data {name}: {c['positions']:,} positions, {c['kept_by_filter']:,} pass the filter, "
                         f"about {c['unique_estimate']:,} different (counted {c['counted']}).")
        else:
            lines.append(f"Data {name}: not counted yet (run with --count-data).")
        if name in KNOWN_SHA:
            lines.append(f"  SHA-256 {KNOWN_SHA[name]} (ODbL credit list)")
    if data_counts and all(data_counts.values()):
        everything = union_estimate(list(data_counts))
        lines.append(f"All data files: {total_source:,} positions pass the filter, about {everything:,} "
                     f"different (estimate, +/- {100 * HLL_ERROR:.1f}%).")
    summary = {"generated": dt.datetime.now().strftime("%Y-%m-%d %H:%M"),
               "best_net": best[0]["Net"] if best else None,
               "best_positions_processed": best[0]["PositionsProcessed"] if best else None,
               "best_unique_positions_estimate": (best[0]["UniquePositionsEstimate"] or None) if best else None,
               "all_nets_positions_processed": sum(r["PositionsProcessed"] for r in rows),
               "all_data_positions_kept": total_source if data_counts and all(data_counts.values()) else None,
               "all_data_unique_positions_estimate": union_estimate(list(data_counts)) if data_counts else None,
               "unique_estimate_relative_error": round(HLL_ERROR, 4)}
    (history / "TRAINING-TOTALS.json").write_text(json.dumps(summary, indent=2) + "\n")
    text = "\n".join(lines) + "\n"
    (history / "TRAINING-TOTALS.txt").write_text(text)
    if not a.quiet:
        print(text, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
