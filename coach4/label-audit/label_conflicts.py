"""Check 1: score-vs-result conflicts in the V2 self-play pools.

Read-only and light (no engine, no training): safe to run while matches play.
For every row it compares the Stockfish score (raw cp, White's view) with the
game's result:
  - conflict loss: Stockfish gives one side >= --threshold cp, and that side lost;
  - big-score draw: Stockfish gives one side >= --threshold cp, and the game was drawn.
It also reports how far the trainer's two targets pull apart: the label's win
chance (sigmoid(label/400)) against the result the WDL share (0.3) pulls toward.

Writes SUMMARY.txt, summary.json and conflict-rows.tsv (pool, game, ply, key,
raw, label, result) for a later slice test. Nothing in the pools is changed.
"""
import argparse, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from audit_common import pools, rows, phase_of, raw_band, chance, write_json, RAW_BANDS  # noqa: E402

PLY_BUCKETS = [(0, 39), (40, 79), (80, 119), (120, 10**9)]


def ply_bucket(ply):
    for lo, hi in PLY_BUCKETS:
        if lo <= ply <= hi:
            return f"{lo}-{hi}" if hi < 10**9 else f"{lo}+"
    return "?"


class Tally:
    def __init__(self):
        self.n = self.loss = self.draw = self.big = self.decisive = 0
        self.gap = 0.0

    def add(self, big, loss, draw, gap, decisive):
        self.n += 1
        self.big += big
        self.loss += loss
        self.draw += draw
        if decisive:
            self.decisive += 1
            self.gap += gap

    def line(self, name):
        pct = lambda a, b: f"{100.0 * a / b:6.2f}%" if b else "     -"
        mean_gap = f"{100.0 * self.gap / self.decisive:5.1f}" if self.decisive else "    -"
        return (f"{name:<28}{self.n:>10,}{pct(self.big, self.n):>10}{pct(self.loss, self.big):>12}"
                f"{pct(self.draw, self.big):>13}{pct(self.loss, self.n):>12}{mean_gap:>10}")

    def json(self):
        return dict(rows=self.n, big_score_rows=self.big, conflict_losses=self.loss, big_score_draws=self.draw,
                    conflict_loss_share_of_big=(self.loss / self.big if self.big else None),
                    big_draw_share_of_big=(self.draw / self.big if self.big else None),
                    conflict_loss_share_of_all=(self.loss / self.n if self.n else None),
                    mean_label_vs_result_gap_points_decisive=(100 * self.gap / self.decisive if self.decisive else None))


HEADER = (f"{'':<28}{'Rows':>10}{'Big score':>10}{'Lost (big)':>12}{'Drawn (big)':>13}"
          f"{'Lost (all)':>12}{'Gap pts':>10}")


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--root", default=r"G:\nnue-data\selfplay-relabel")
    a.add_argument("--pattern", default="*-leela-v2-raw400")
    a.add_argument("--threshold", type=int, default=150, help="raw Stockfish cp that counts as 'clearly better'")
    a.add_argument("--out", default="")
    args = a.parse_args()
    found = pools(args.root, args.pattern)
    if not found:
        sys.exit(f"No finished V2 pools under {args.root} matching {args.pattern}")
    out = args.out or os.path.join(r"G:\nnue-data\label-audit", "conflicts-" + datetime.datetime.now().strftime("%Y%m%d-%H%M%S"))
    os.makedirs(out, exist_ok=False)
    groups = collections.defaultdict(Tally)
    games_with_conflict = collections.defaultdict(set)
    with open(os.path.join(out, "conflict-rows.tsv"), "w", encoding="utf-8", newline="\n") as conflicts:
        conflicts.write("pool\tgame_id\tply\tzobrist_key\traw_stockfish_cp_white\tlabel_cp_white\tresult_white\tkind\n")
        for pool in found:
            name = os.path.basename(pool)
            print(f"Reading {name} ...", flush=True)
            for row in rows(pool):
                raw = int(row["raw_stockfish_cp_white"])
                label = int(row["stockfish_cp_white"])
                result = float(row["result_white"])
                ply = int(row["ply"])
                big = abs(raw) >= args.threshold
                favoured_lost = big and ((raw > 0 and result == 0.0) or (raw < 0 and result == 1.0))
                drawn = big and result == 0.5
                decisive = result != 0.5
                gap = abs(chance(label) - result)
                keys = ["all", "pool " + name[:23], "band " + raw_band(raw), "phase " + phase_of(row["fen"]),
                        "ply " + ply_bucket(ply), f"band {raw_band(raw)} / {phase_of(row['fen'])}"]
                for key in keys:
                    groups[key].add(big, favoured_lost, drawn, gap, decisive)
                if favoured_lost or drawn:
                    kind = "loss" if favoured_lost else "draw"
                    if favoured_lost:
                        games_with_conflict[name].add(row["game_id"])
                    conflicts.write(f"{name}\t{row['game_id']}\t{ply}\t{row['zobrist_key']}\t{raw}\t{label}\t{row['result_white']}\t{kind}\n")
    bands = [f"{lo}-{hi}" for lo, hi in RAW_BANDS]
    phases = ("opening", "middlegame", "endgame")
    plies = [f"{lo}-{hi}" if hi < 10**9 else f"{lo}+" for lo, hi in PLY_BUCKETS]
    order = (["all"] + sorted(k for k in groups if k.startswith("pool ")) + [f"band {b}" for b in bands]
             + [f"phase {p}" for p in phases] + [f"ply {p}" for p in plies]
             + [f"band {b} / {p}" for b in bands for p in phases])
    order = [k for k in order if k in groups]
    lines = [f"Self-play score-vs-result conflicts, threshold {args.threshold} raw cp (White's view), pools: {len(found)}",
             "Big score = |raw| >= threshold. Lost (big) = favoured side lost, as a share of big-score rows.",
             "Drawn (big) = game drawn though one side was clearly better. Lost (all) = conflict losses over all rows.",
             "Gap pts = mean |label win chance - result| on decisive games, in win-chance points (0-100).", "", HEADER]
    lines += [groups[k].line(k) for k in order]
    lines += ["", "Games with at least one conflict loss: " + ", ".join(f"{p[:23]} {len(g):,}" for p, g in sorted(games_with_conflict.items())),
              "Conflict rows written to conflict-rows.tsv (for a later slice test). No pool was changed."]
    text = "\n".join(lines)
    print(text)
    with open(os.path.join(out, "SUMMARY.txt"), "w", encoding="utf-8") as handle:
        handle.write(text + "\n")
    write_json(os.path.join(out, "summary.json"), dict(threshold=args.threshold, pools=found,
               groups={k: groups[k].json() for k in order},
               games_with_conflict_loss={p: len(g) for p, g in games_with_conflict.items()}))
    print(f"\nResults: {out}")


if __name__ == "__main__":
    main()
