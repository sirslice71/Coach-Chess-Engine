"""Check 3: did the self-play fine-tune pull the net away from Leela's judgement? (Run after the matches.)

Scores the same positions with each net through Coach's own net code
(coach4-nnue-check.exe, the exact integer evaluation Coach plays with) and
compares them, in win-chance points, with two references:
  1. Leela: the 2,000 January Leela positions from the scale audit (Leela's score).
     Both fine-tunes trained on the same Leela data, so this is a like-for-like
     drift check, though not unseen data.
  2. Deep Stockfish: the check-2 sample (deep-sample.csv), deep label on the V2 curve.
Reports per net: error (RMS) and bias (net minus reference) against each, by phase,
plus test-minus-control. No training, no matches.
"""
import argparse, csv, glob, math, os, subprocess, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from audit_common import phase_of, chance, write_json  # noqa: E402

PHASES = ("opening", "middlegame", "endgame")


def best_net(pointer):
    first = open(pointer, encoding="utf-8-sig").readline().strip().strip('"')
    return first if os.path.isabs(first) else os.path.join(os.path.dirname(pointer), first)


def evaluate(check_exe, net, fens):
    """White-view cp from Coach's integer net evaluation, one per FEN, in order."""
    with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False, encoding="utf-8") as handle:
        handle.write("\n".join(fens) + "\n")
        name = handle.name
    try:
        out = subprocess.run([check_exe, net, name, "--plies", "0"], check=True, capture_output=True, text=True).stdout
    finally:
        os.unlink(name)
    values = [int(line.split("\t")[0]) for line in out.splitlines() if line.count("\t") >= 2 and line.split("\t")[0].lstrip("-").isdigit()]
    if len(values) != len(fens):
        sys.exit(f"Expected {len(fens)} evaluations from {net}, got {len(values)}")
    return [v if fen.split()[1] == "w" else -v for v, fen in zip(values, fens)]


def compare(pred, target, phases):
    out = {}
    for group in ("all",) + PHASES:
        idx = [i for i, p in enumerate(phases) if group == "all" or p == group]
        if not idx:
            continue
        d = [100 * (chance(pred[i]) - chance(target[i])) for i in idx]
        out[group] = dict(n=len(idx), rms_points=math.sqrt(sum(x * x for x in d) / len(d)), bias_points=sum(d) / len(d))
    return out


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--check-exe", default=r"G:\coach4\coach3\target\release\coach4-nnue-check.exe")
    a.add_argument("--best-pointer", default=r"G:\coach4\coach4\pack\BEST_NET.txt")
    a.add_argument("--self3", default=r"G:\nnue-data\finetune-tests\ft-q1536-2m-self3-v2-8\quantised.bin")
    a.add_argument("--self0", default=r"G:\nnue-data\finetune-tests\ft-q1536-2m-self0-v2-8\quantised.bin")
    a.add_argument("--leela-csv", default=r"G:\nnue-data\leela-scale-audit\muse42-2000-be73048-analysis\leela-scale-audit.csv")
    a.add_argument("--deep-csv", default="", help="check-2 deep-sample.csv; default: newest under <data>\\label-audit")
    a.add_argument("--data", default=r"G:\nnue-data")
    a.add_argument("--out", default="")
    args = a.parse_args()
    nets = {"best": best_net(args.best_pointer), "self3 (test)": args.self3, "self0 (control)": args.self0}
    for name, path in [("check exe", args.check_exe)] + list(nets.items()):
        if not os.path.isfile(path):
            sys.exit(f"Missing {name}: {path}")
    sets = {}
    if os.path.isfile(args.leela_csv):
        rows = list(csv.DictReader(open(args.leela_csv, newline="", encoding="utf-8")))
        rows = [r for r in rows if r.get("leela_white_cp", "") not in ("", None)]
        sets["Leela (Jan audit sample)"] = ([r["fen"] for r in rows], [int(float(r["leela_white_cp"])) for r in rows])
    else:
        print(f"Leela sample not found, skipped: {args.leela_csv}")
    deep = args.deep_csv or max(glob.glob(os.path.join(args.data, "label-audit", "deep-*", "deep-sample.csv")), default="", key=os.path.getmtime)
    if deep and os.path.isfile(deep):
        rows = list(csv.DictReader(open(deep, newline="", encoding="utf-8")))
        sets["Self-play, deep Stockfish"] = ([r["fen"] for r in rows], [int(r["deep_label"]) for r in rows])
        sets["Self-play, stored 50k label"] = ([r["fen"] for r in rows], [int(r["label"]) for r in rows])
    else:
        print("No check-2 deep sample found; self-play comparison skipped (run deep_rescore.py first).")
    if not sets:
        sys.exit("No reference positions available")
    report, lines = {}, []
    for set_name, (fens, target) in sets.items():
        phases = [phase_of(f) for f in fens]
        report[set_name] = {}
        lines += ["", f"{set_name}: {len(fens)} positions. RMS and bias in win-chance points (net minus reference).",
                  f"{'':<18}" + "".join(f"{g:>22}" for g in ("all",) + PHASES)]
        preds = {}
        for net_name, path in nets.items():
            preds[net_name] = evaluate(args.check_exe, path, fens)
            res = compare(preds[net_name], target, phases)
            report[set_name][net_name] = res
            lines.append(f"{net_name:<18}" + "".join(
                f"{res[g]['rms_points']:>10.2f} ({res[g]['bias_points']:+6.2f})" if g in res else f"{'-':>22}" for g in ("all",) + PHASES))
        t3, t0 = report[set_name]["self3 (test)"], report[set_name]["self0 (control)"]
        lines.append(f"{'test - control':<18}" + "".join(
            f"{t3[g]['rms_points'] - t0[g]['rms_points']:>+10.2f}{'':>12}" if g in t3 else f"{'-':>22}" for g in ("all",) + PHASES))
    text = "Net drift check (lower RMS = closer to the reference)" + "\n".join(lines)
    print(text)
    out = args.out or os.path.join(args.data, "label-audit", "drift")
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "SUMMARY.txt"), "w", encoding="utf-8") as handle:
        handle.write(text + "\n")
    write_json(os.path.join(out, "summary.json"), dict(nets=nets, deep_sample=deep, report=report))
    print(f"\nResults: {out}")


if __name__ == "__main__":
    main()
