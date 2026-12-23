"""Check 2: are the 50,000-node self-play labels right? (CPU-heavy: run only after the matches.)

Draws a stratified sample of self-play positions from the V2 pools (equal shares
per raw-score band x game phase, fixed seed), rescores each with Stockfish 19 at
a much deeper limit (default 5,000,000 nodes, Threads 1, Hash 64, several
engines in parallel), maps the deep score through the same V2 curve, and
compares it with the stored label.

Reports, by band and phase: mean raw-cp change, sign flips, the label change in
win-chance points, the share moved by more than 10 points, and whether the deep
or the shallow score predicts the game result better (Brier score).
Writes SUMMARY.txt, summary.json and deep-sample.csv (used by check 3).
No training, no matches, no pool is changed.
"""
import argparse, collections, csv, datetime, glob, hashlib, os, queue, random, subprocess, sys, threading, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from audit_common import pools, rows, phase_of, raw_band, chance, load_v2, write_json, RAW_BANDS  # noqa: E402

SF19_SHA256 = "45bc8e4969147db9c2eb533810637994619bff0eacc81ccfd9854394901bcbd0"
PHASES = ("opening", "middlegame", "endgame")


def find_stockfish(given, data):
    if given:
        return given
    hits = [p for p in glob.glob(os.path.join(data, "stockfish-19", "**", "*stockfish*.exe"), recursive=True)]
    if len(hits) != 1:
        sys.exit(f"Expected one Stockfish 19 exe under {os.path.join(data, 'stockfish-19')}, found {len(hits)}; pass --stockfish")
    return hits[0]


def sample(found, total, seed):
    cells = [(f"{lo}-{hi}", p) for lo, hi in RAW_BANDS for p in PHASES]
    want = max(1, total // len(cells))
    rng = random.Random(seed)
    seen = collections.Counter()
    keep = collections.defaultdict(list)
    for pool in found:
        name = os.path.basename(pool)
        print(f"Sampling {name} ...", flush=True)
        for row in rows(pool):
            raw = int(row["raw_stockfish_cp_white"])
            cell = (raw_band(raw), phase_of(row["fen"]))
            seen[cell] += 1
            item = dict(pool=name, game_id=row["game_id"], ply=row["ply"], fen=row["fen"], raw50k=raw,
                        label=int(row["stockfish_cp_white"]), result=float(row["result_white"]),
                        band=cell[0], phase=cell[1])
            bucket = keep[cell]
            if len(bucket) < want:
                bucket.append(item)
            else:
                j = rng.randrange(seen[cell])
                if j < want:
                    bucket[j] = item
    picked = [item for cell in cells for item in keep.get(cell, [])]
    rng.shuffle(picked)
    print(f"Sample: {len(picked)} positions ({want} per band x phase cell where available)", flush=True)
    return picked


class Engine:
    def __init__(self, path, hash_mb):
        self.p = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        self.send("uci")
        self.wait("uciok")
        for cmd in ("setoption name Threads value 1", f"setoption name Hash value {hash_mb}",
                    "setoption name UCI_ShowWDL value true", "isready"):
            self.send(cmd)
        self.wait("readyok")

    def send(self, cmd):
        self.p.stdin.write(cmd + "\n")
        self.p.stdin.flush()

    def wait(self, token):
        while True:
            line = self.p.stdout.readline()
            if not line:
                raise RuntimeError("Stockfish exited")
            if line.startswith(token):
                return line

    def score(self, fen, nodes):
        self.send("ucinewgame")
        self.send(f"position fen {fen}")
        self.send(f"go nodes {nodes}")
        last = None
        while True:
            line = self.p.stdout.readline()
            if not line:
                raise RuntimeError("Stockfish exited")
            if line.startswith("info") and " score " in line and "lowerbound" not in line and "upperbound" not in line:
                last = line
            if line.startswith("bestmove"):
                break
        parts = last.split()
        kind, value = parts[parts.index("score") + 1], int(parts[parts.index("score") + 2])
        depth = int(parts[parts.index("depth") + 1]) if "depth" in parts else 0
        wdl = parts[parts.index("wdl") + 1:parts.index("wdl") + 4] if "wdl" in parts else ["", "", ""]
        white = fen.split()[1] == "w"
        sign = 1 if white else -1
        if kind == "mate":
            return dict(deep_raw="", deep_mate=sign * value, deep_depth=depth, deep_wdl=" ".join(wdl))
        return dict(deep_raw=sign * value, deep_mate="", deep_depth=depth, deep_wdl=" ".join(wdl))

    def close(self):
        try:
            self.send("quit")
            self.p.wait(timeout=10)
        except Exception:
            self.p.kill()


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--root", default=r"G:\nnue-data\selfplay-relabel")
    a.add_argument("--pattern", default="*-leela-v2-raw400")
    a.add_argument("--data", default=r"G:\nnue-data")
    a.add_argument("--datagen", default=r"G:\coach4-datagen\coach4\datagen", help="folder with label_transforms.py and maps")
    a.add_argument("--stockfish", default="")
    a.add_argument("--positions", type=int, default=2000)
    a.add_argument("--nodes", type=int, default=5_000_000)
    a.add_argument("--workers", type=int, default=16)
    a.add_argument("--hash", type=int, default=64)
    a.add_argument("--seed", type=int, default=20261222)
    a.add_argument("--out", default="")
    args = a.parse_args()
    to_label = load_v2(args.datagen)
    sf = find_stockfish(args.stockfish, args.data)
    sha = hashlib.sha256(open(sf, "rb").read()).hexdigest()
    print(f"Stockfish: {sf} (SHA-256 {sha}{', matches SF19 used for labels' if sha == SF19_SHA256 else ', NOT the SF19 build used for labels'})")
    found = pools(args.root, args.pattern)
    if not found:
        sys.exit(f"No finished V2 pools under {args.root}")
    out = args.out or os.path.join(args.data, "label-audit", "deep-" + datetime.datetime.now().strftime("%Y%m%d-%H%M%S"))
    os.makedirs(out, exist_ok=False)
    picked = sample(found, args.positions, args.seed)
    jobs = queue.Queue()
    for i, item in enumerate(picked):
        jobs.put((i, item))
    done = []
    lock = threading.Lock()
    start = time.time()

    def worker():
        engine = Engine(sf, args.hash)
        try:
            while True:
                try:
                    i, item = jobs.get_nowait()
                except queue.Empty:
                    return
                item.update(engine.score(item["fen"], args.nodes))
                with lock:
                    done.append(item)
                    if len(done) % 50 == 0 or len(done) == len(picked):
                        rate = len(done) / max(1e-9, time.time() - start)
                        print(f"  {len(done)}/{len(picked)} rescored, about {(len(picked) - len(done)) / rate / 60:.0f} min left", flush=True)
        finally:
            engine.close()

    threads = [threading.Thread(target=worker) for _ in range(min(args.workers, len(picked)))]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    if len(done) != len(picked):
        sys.exit("Some positions were not rescored")

    for item in done:
        if item["deep_mate"] != "":
            item["deep_label"] = 2500 if int(item["deep_mate"]) > 0 else -2500
        else:
            item["deep_label"] = to_label(int(item["deep_raw"]))
        item["shift_points"] = round(100 * (chance(item["deep_label"]) - chance(item["label"])), 3)

    fields = ["pool", "game_id", "ply", "phase", "band", "fen", "raw50k", "label", "result", "deep_raw", "deep_mate",
              "deep_depth", "deep_wdl", "deep_label", "shift_points"]
    with open(os.path.join(out, "deep-sample.csv"), "w", newline="", encoding="utf-8") as handle:
        w = csv.DictWriter(handle, fieldnames=fields, extrasaction="ignore")
        w.writeheader()
        w.writerows(done)

    def stats(items):
        n = len(items)
        if not n:
            return None
        cp = [abs(int(x["deep_raw"]) - x["raw50k"]) for x in items if x["deep_raw"] != ""]
        flips = sum(1 for x in items if x["deep_raw"] != "" and abs(x["raw50k"]) >= 30 and abs(int(x["deep_raw"])) >= 30
                    and (x["raw50k"] > 0) != (int(x["deep_raw"]) > 0))
        shift = [abs(x["shift_points"]) for x in items]
        brier_shallow = sum((chance(x["label"]) - x["result"]) ** 2 for x in items) / n
        brier_deep = sum((chance(x["deep_label"]) - x["result"]) ** 2 for x in items) / n
        return dict(n=n, mean_abs_raw_change=(sum(cp) / len(cp) if cp else None), sign_flips=flips,
                    mean_abs_shift_points=sum(shift) / n, share_shift_over_10=sum(1 for s in shift if s > 10) / n,
                    mates_found=sum(1 for x in items if x["deep_mate"] != ""),
                    brier_shallow=brier_shallow, brier_deep=brier_deep)

    groups = {"all": done}
    for lo, hi in RAW_BANDS:
        groups[f"band {lo}-{hi}"] = [x for x in done if x["band"] == f"{lo}-{hi}"]
    for p in PHASES:
        groups[f"phase {p}"] = [x for x in done if x["phase"] == p]
    result = {k: stats(v) for k, v in groups.items() if v}
    lines = [f"Deep rescore: {len(done)} positions, Stockfish {args.nodes:,} nodes vs the stored 50,000-node labels (V2 curve)",
             "Shift pts = label change in win-chance points (0-100). Brier: lower predicts the game result better.", "",
             f"{'':<22}{'N':>6}{'|d raw| cp':>12}{'Flips':>7}{'|Shift| pts':>13}{'Shift>10':>10}{'Mates':>7}{'Brier 50k':>11}{'Brier deep':>12}"]
    for k, s in result.items():
        lines.append(f"{k:<22}{s['n']:>6}{(s['mean_abs_raw_change'] or 0):>12.1f}{s['sign_flips']:>7}{s['mean_abs_shift_points']:>13.2f}"
                     f"{100 * s['share_shift_over_10']:>9.1f}%{s['mates_found']:>7}{s['brier_shallow']:>11.4f}{s['brier_deep']:>12.4f}")
    lines += ["", f"Elapsed {(time.time() - start) / 60:.1f} min with {len(threads)} engines. Sample: deep-sample.csv"]
    text = "\n".join(lines)
    print(text)
    with open(os.path.join(out, "SUMMARY.txt"), "w", encoding="utf-8") as handle:
        handle.write(text + "\n")
    write_json(os.path.join(out, "summary.json"), dict(nodes=args.nodes, stockfish=sf, stockfish_sha256=sha, seed=args.seed,
                                                       pools=found, groups=result))
    print(f"\nResults: {out}")


if __name__ == "__main__":
    main()
