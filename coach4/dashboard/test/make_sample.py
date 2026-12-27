"""Builds a sample Coach folder that looks like Sir's PC (G:\\coach4) for
testing update_dashboard.ps1: a best net, the Elo history log, a running tune
check match, a finished clock-lead pack, a calibration, a search tune half
done, and an overnight training log.

    python3 make_sample.py <empty folder>

Match logs copy fastchess 1.x's results block (printed every 10 games with
-ratinginterval 10). Times are set relative to now, so "running" items look
running when the updater reads them straight after.
"""
import os
import sys
import time
from pathlib import Path

root = Path(sys.argv[1])
here = Path(__file__).resolve().parent
repo = here.parent.parent.parent
now = time.time()


def write(rel, text, age_min=0.0):
    p = root / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text, encoding="utf-8")
    t = now - age_min * 60
    os.utime(p, (t, t))
    return p


def block(a, b, tc, games, w, l, d, elo, err, los, llr=None, llr_pct=None):
    pts = w + d / 2
    out = [
        "--------------------------------------------------",
        f"Results of {a} vs {b} ({tc}, 1t, 16MB, 8moves_v3.pgn):",
        f"Elo: {elo:.2f} +/- {err:.2f}, nElo: {elo * 1.4:.2f} +/- {err * 1.4:.2f}",
        f"LOS: {los:.2f} %, DrawRatio: 41.20 %, PairsRatio: 1.15",
        f"Games: {games}, Wins: {w}, Losses: {l}, Draws: {d}, Points: {pts:.1f} ({100 * pts / games:.2f} %)",
        "Ptnml(0-2): [4, 61, 130, 79, 6], WL/DD Ratio: 1.10",
    ]
    if llr is not None:
        out.append(f"LLR: {llr:.2f} ({llr_pct:.1f}%) (-2.94, 2.94) [0.00, 10.00]")
    out.append("--------------------------------------------------")
    return "\n".join(out) + "\n"


# The engine's version, as coach4/nnue has it since Dec 20 (1d40781).
write("coach3/Cargo.toml", '[package]\nname = "coach-engine"\nversion = "4.0.0"\nedition = "2021"\n\n[dependencies]\nfoo = { version = "1.2.3" }\n', 3000)

net = r"G:\coach4\coach4\trainer\overnight\nets\net-a7109845c620.bin"
write("coach4/pack/BEST_NET.txt",
      f"{net}\nSHA-256: a7109845c620e1d2f3a4b5c6d7e8f90112233445566778899aabbccddeeff00\n"
      "From: new-q1536-w30-sb80 (overnight queue, Dec 19)\npromoted by hand: +20.9 +/- 15.4 vs a4fdb2f2\n", 1100)
write("coach4/trainer/overnight/BEST_NET.txt", r"G:\coach4\coach4\trainer\overnight\nets\net-a4fdb2f27676.bin" + "\n", 1500)

# Elo history: the seed plus two rows the pack scripts would have added.
seed = (repo / "coach4/pack/elo-history-seed.csv").read_text(encoding="utf-8")
write("coach4/pack/elo-history-seed.csv", seed, 2000)
# As on Sir's PC: -Scan logged the q1536 match as "undecided" (same Id as the
# seed's "kept (by hand)" row) and the calibration file at its own time.
scanned = [l for l in seed.rstrip("\n").split("\n") if not l.startswith('"q1536-w30-sb80_vs_a4fdb2f2_10p01"')]
scanned += [
    '"q1536-w30-sb80_vs_a4fdb2f2_10p01","2026-12-19 00:20","net (overnight)","new-q1536-w30-sb80","best-a4fdb2f2","10+0.1","1000","53%","+20.9 +/- 15.4","UNDECIDED: the SPRT did not decide in 1000 games (LLR 2.01 of 2.94)","undecided",""',
    '"calibration-20261218-2135","2026-12-18 21:35","calibration","net net-a4fdb2f27676.bin","CCRL Blitz ladder","10+0.1","1200","","CCRL 3179 +/- 26","estimate","measured","found by -Scan"',
    # The clock-lead gauntlet as run_clocklead_gauntlet.ps1 logs it: one combined
    # row (passed, not yet marked kept) and one row per opponent match.
    '"gauntlet_clocklead_a7109845_8p01","2026-12-20 00:35","option: clock-lead (gauntlet)","ClockLeadExtension on","ClockLeadExtension off, vs Jackknife-2.0.0, Mantissa, Bit-Genie","8+0.1","12006 per version","on 52.1%, off 50.0%","+14.3 +/- 13.0","PASS: on beat off","passed (not yet kept)","net net-a7109845c620.bin; results in pack\\matches\\gauntlet"',
    '"gauntlet_on_vs_Mantissa_8p01","2026-12-20 00:20","gauntlet match","coach4 (ClockLeadExtension=true)","Mantissa ()","8+0.1","4002","47.4%","-18.1 +/- 9.5","REJECT: below 48%.","part of a gauntlet",""',
]
rows = "\n".join(scanned) + "\n" + "\n".join([
    '"clocklead_vs_q1536_10p01","2026-12-19 20:40","option: clock-lead","coach4-clocklead (ClockLead=true)","coach4 (ClockLead=false)","10+0.1","1500","50.6%","+4.2 +/- 9.8","UNDECIDED: the SPRT did not decide in 1500 games (LLR 0.61 of 2.94); coach4-clocklead scored 50.6%.","undecided",""',
]) + "\n"
write("coach4/pack/history/ELO-HISTORY.csv", rows, 300)

# A running tune check match: 640 of 1,500 games played, log written 20 s ago.
tune = "coach4/pack/matches/tune_a7109845_3f9c2e1d_10p01"
write(f"{tune}/settings.txt",
      "candidate: coach4-tuned, exe sha256 ab12, options Tune_LMR_BASE=78;Tune_RFP_MARGIN=71\ncandidate files: \n"
      "baseline: coach4, exe sha256 ab12, options \nbaseline files: \ntc: 10+0.1\npairs: 750\n"
      "sprt: elo0=0 elo1=10 alpha=0.05 beta=0.05\nbaseline not coach: False\nconcurrency: 18\n", 30)
log = "".join(["Started game 1 of 1500 (coach4-tuned vs coach4)\n"] + [
    block("coach4-tuned", "coach4", "10+0.1", g, int(g * .36), int(g * .32), g - int(g * .36) - int(g * .32), 13.9, 34 - g / 40, 80 + g / 100, g / 600, g / 60)
    for g in range(10, 650, 10)] + ["Finished game 640 (coach4 vs coach4-tuned): 1/2-1/2 {Draw by 3-fold repetition}\n"])
write(f"{tune}/match.log", log, 0.3)

# A finished clock-lead pack (SUMMARY.txt as run_pack.ps1 writes it).
cl = "coach4/pack/matches/clocklead_vs_q1536_10p01"
write(f"{cl}/settings.txt", "tc: 10+0.1\npairs: 750\nsprt: elo0=0 elo1=10 alpha=0.05 beta=0.05\n", 300)
write(f"{cl}/match.log", block("coach4-clocklead", "coach4", "10+0.1", 1500, 520, 502, 478, 4.17, 9.8, 79.8, 0.61, 20.7), 301)
write(f"{cl}/SUMMARY.txt", "\n".join([
    "Coach pack: coach4-clocklead (ClockLead=true) vs coach4 (ClockLead=false) at 10+0.1",
    "Games: 1500, coach4-clocklead score 50.6%",
    "Elo: 4.17 +/- 9.80, nElo: 5.84 +/- 13.72",
    "UNDECIDED: the SPRT did not decide in 1500 games (LLR 0.61 of 2.94); coach4-clocklead scored 50.6%. Not a pass: raise the game limit to settle it.",
    "Time losses and crashes (from games.pgn): none"]) + "\n", 300)
# An old run moved aside by run_pack.ps1: must be ignored.
write(f"{cl}-old-20261219-180000/match.log", "old\n", 600)

# Calibration results and one of its matches.
write("coach4/pack/calibration/CALIBRATION-RESULTS-10p01.txt", "\n".join([
    "Coach 4.0 calibration at 10+0.1",
    r"Net: G:\coach4\coach4\trainer\overnight\nets\net-a4fdb2f27676.bin",
    "Combined estimate: 3179 +/- 26 (95%), from 1200 games",
    "No games lost on time, by a crash or by an illegal move in these matches."]) + "\n", 1150)
# Match the fixed history row, otherwise this appears to be a new calibration
# once the runner date is outside the three-day deduplication window.
stamp = time.mktime((2026,12,18,21,35,0,0,0,-1))
os.utime(root/"coach4/pack/calibration/CALIBRATION-RESULTS-10p01.txt",(stamp,stamp))
write("coach4/pack/calibration/matches/calib_a4fdb2f2_vs_Mantissa_10p01/SUMMARY.txt", "\n".join([
    "Coach pack: coach4 (EvalFile=net-a4fdb2f27676.bin) vs Mantissa () at 10+0.1",
    "Games: 200, coach4 score 46.3%", "Elo: -25.8 +/- 40.1", "REJECT: below 48%.", "Time losses and crashes (from games.pgn): none"]) + "\n", 1160)

# A search tune about 60% done.
run = "coach4/pack/search-tune/run-a7109845"
write(f"{run}/config.txt", f"engine G:\\coach4\\coach4\\pack\\search-tune\\coach4-tune.exe\nnet {net}\ntc 8+0.08\nconcurrency 18\npairs 18\ngames 40000\nhash 16\n", 900)
params = [("LMR_BASE", 77, 78), ("LMR_DIV", 225, 219), ("RFP_MARGIN", 75, 71), ("NMP_BASE", 3, 3), ("ASP_WINDOW", 25, 22),
          ("FUTILITY_MARGIN", 100, 108), ("SEE_QUIET", -60, -57), ("HISTORY_DIV", 8192, 8013)]
lines = ["Coach 4.0 search re-tune: round 672 of 1111, 24192 games at 8+0.08.",
         "Games lost on time: 3, by a crash or stall: 0, by an illegal move: 0.",
         "Setting                           start    now"]
lines += [f"{n:<32} {a:>6} {b:>6}" for n, a, b in params]
lines += ["", "To make these the defaults after a passed check, replace the PARAMS table in", "coach3/src/coach2_search/tune.rs with this one:"]
write(f"{run}/TUNE-RESULTS.txt", "\n".join(lines) + "\n", 0.5)
hist = ["round,wins,losses,draws," + ",".join(n for n, _, _ in params) + ",time_losses,crashes,illegal"]
for r in range(1, 673):
    hist.append(f"{r},12,11,13," + ",".join(str(b) for _, _, b in params) + ",0,0,0")
write(f"{run}/history.csv", "\n".join(hist) + "\n", 0.5)
write(f"{run}/round/round.pgn", '[Event "?"]\n', 0.2)

# An older tune written by the first tuner version: no "Games lost" line.
old = "coach4/pack/search-tune/run-a4fdb2f2"
write(f"{old}/TUNE-RESULTS.txt", "\n".join([
    "Coach 4.0 search re-tune: round 50 of 50, 1800 games at 8+0.08.",
    "Setting                           start    now",
    "LMR_BASE                             77     79",
    "LMR_DIV                             225    225",
    "RFP_MARGIN                           75     73", ""]) + "\n", 3000)

# A net vs release match that stopped a day ago (no SUMMARY.txt): not running.
stopped = "coach4/pack/matches/nnue_vs_v300_97b67b7f_10p01"
write(f"{stopped}/settings.txt", "tc: 10+0.1\npairs: 750\nsprt: \n", 1500)
write(f"{stopped}/match.log", "Started game 1 of 1500 (coach4-nnue vs coach3)\n", 1500)

# A quick net-vs-best pack at 8+0.1 (up to 4,000 games) that finished with
# run_pack.ps1's time forfeit flag.
nvb = "coach4/trainer/overnight/matches/q2048-w30-sb80_vs_a7109845_8p01"
write(f"{nvb}/settings.txt", "tc: 8+0.1\npairs: 2000\nsprt: elo0=0 elo1=10 alpha=0.05 beta=0.05\n", 200)
write(f"{nvb}/match.log", block("new-q2048-w30-sb80", "best-a7109845", "8+0.1", 2310, 760, 690, 860, 10.5, 11.2, 96.8, 2.95, 100.3), 200)
write(f"{nvb}/SUMMARY.txt", "\n".join([
    "Coach pack: new-q2048-w30-sb80 (EvalFile=net-0b1c2d3e4f50.bin) vs best-a7109845 (EvalFile=net-a7109845c620.bin) at 8+0.1",
    "Games: 2310, new-q2048-w30-sb80 score 51.5%",
    "Elo: 10.54 +/- 11.20, nElo: 14.80 +/- 15.70",
    "PASS: SPRT accepted H1 (elo0=0 elo1=10 alpha=0.05 beta=0.05) after 2310 games: new-q2048-w30-sb80 is stronger.",
    "Time losses and crashes (from games.pgn): new-q2048-w30-sb80 3 on time, 0 crashed, 0 illegal",
    "TIME FORFEIT FLAG: Coach lost 3 game(s) on time (new-q2048-w30-sb80). Check that nothing else ran on this PC (training, another match) before trusting this result."]) + "\n", 200)

# The clock-lead gauntlet's results file (Sir chose it as the calibration on
# Dec 20), written just before its Elo history row (2026-12-20 00:35).
g = write("coach4/pack/matches/gauntlet/GAUNTLET-RESULTS-8p01.txt", "\n".join([
    "Coach 4.0 clock-lead gauntlet at 8+0.1, net net-a7109845c620.bin (SHA-256 a7109845c620e1d2f3)",
    "Each version: 4002 games, 1334 per opponent, the same openings for on and off.", "",
    "Per opponent (Coach's score, Elo from that score, and on minus off):",
    "  Jackknife-2.0.0  on 53.9% (+27 Elo)  off 51.6% (+11 Elo)  on - off +15.9 +/- 22.0 Elo",
    "  Mantissa         on 56.1% (+43 Elo)  off 53.0% (+21 Elo)  on - off +22.1 +/- 22.4 Elo",
    "  Bit-Genie        on 70.9% (+155 Elo)  off 70.1% (+148 Elo)  on - off +4.4 +/- 24.8 Elo", "",
    "Combined: on 60.3%, off 58.2% over the same opponents; on - off +14.3 +/- 13.0 Elo (95%).",
    "ON IS BETTER: the whole 95% range is above zero."]) + "\n")
t = time.mktime((2026, 12, 20, 0, 34, 0, 0, 0, -1))
os.utime(g, (t, t))

# The gauntlet's own matches, one folder down: the finished 8+0.1 gauntlet
# (folders written before its results file) and a 60+0.6 gauntlet that has
# just started (first match running, live score in its match.log).
opps = [("Jackknife-2.0.0", 0.539, 0.516), ("Mantissa", 0.561, 0.530), ("Bit-Genie", 0.709, 0.701)]
for i, (o, son, soff) in enumerate(opps):
    for v, sc in (("on", son), ("off", soff)):
        d = f"coach4/pack/matches/gauntlet/gauntlet_{v}_vs_{o}_A7109845_8p01"
        w = int(1334 * (sc - 0.2)); l = int(1334 * (0.8 - sc)); dr = 1334 - w - l
        files = [write(f"{d}/settings.txt", "tc: 8+0.1\npairs: 667\nsprt: \n"),
                 write(f"{d}/match.log", block(f"clocklead-{v}", o, "8+0.1", 1334, w, l, dr, 10.0, 15.0, 90.0)),
                 write(f"{d}/SUMMARY.txt", "\n".join([
                     f"Coach pack: clocklead-{v} vs {o} at 8+0.1", f"Games: 1334, clocklead-{v} score {100 * sc:.1f}%",
                     "Elo: 10.00 +/- 15.00", f"PASS: clocklead-{v} scored above 50%.", "Time losses and crashes (from games.pgn): none"]) + "\n")]
        for f in files:
            tt = t - (60 - 10 * i - (5 if v == "off" else 0)) * 60
            os.utime(f, (tt, tt))
probe = write("coach4/pack/matches/gauntlet/probe_on_vs_Mantissa_A7109845_8p01/probe.log", "info string clocklead extensions 1\n")
write("coach4/pack/matches/gauntlet/probe_on_vs_Mantissa_A7109845_8p01/DONE.txt", "2026-12-20 00:33\n")
os.utime(probe, (t - 120, t - 120))
d60 = "coach4/pack/matches/gauntlet/gauntlet_on_vs_Jackknife-2.0.0_A7109845_60p06"
write(f"{d60}/settings.txt", "tc: 60+0.6\npairs: 250\nsprt: \n", 30)
write(f"{d60}/match.log", block("clocklead-on", "Jackknife-2.0.0", "60+0.6", 40, 15, 11, 14, 34.9, 60.0, 78.0), 0.5)

# Training totals from training_totals.py (coach4/nnue fee9b65).
write("coach4/pack/history/TRAINING-TOTALS.csv", "\r\n".join([
    "Net,Checkpoint,Superbatches,PositionsProcessed,SourcePositionsKept,UniquePositionsEstimate,HiddenFromFileSize,DataFiles,DataSource,NetSha12,TrainedOn,Best",
    "coach4-768x256-40,coach4-768x256-40-40,40,4000317440,1100000000,987654321,256,test80-2024-01-jan-2tb7p.min-v2.v6.binpack,settings.cmd default (assumed),1f2e3d4c5b6a,2026-12-18 12:40,",
    "q1024-w30-sb80,q1024-w30-sb80-80,80,8000634880,1100000000,987654321,1024,test80-2024-01-jan-2tb7p.min-v2.v6.binpack,queue file,a4fdb2f27676,2026-12-18 23:10,",
    "q1536-w30-sb80,q1536-w30-sb80-80,80,8000634880,1100000000,987654321,1536,test80-2024-01-jan-2tb7p.min-v2.v6.binpack,queue file,a7109845c620,2026-12-19 00:50,yes",
    "q1024-2m-sb160,q1024-2m-sb160-160,160,16001269760,,,1024,test80-2024-01-jan-2tb7p.min-v2.v6.binpack + test80-2024-02-feb-2tb7p.min-v2.v6.binpack,queue file,0b1c2d3e4f50,2026-12-19 01:30,",
    ""]), 60)
write("coach4/pack/history/TRAINING-TOTALS.json", '{"generated": "2026-12-20 12:31", "best_net": "q1536-w30-sb80", "best_positions_processed": 8000634880, "best_unique_positions_estimate": 987654321, "all_nets_positions_processed": 36002856960, "all_data_positions_kept": null, "all_data_unique_positions_estimate": 1500000000, "unique_estimate_relative_error": 0.0041}\n', 60)
write("coach4/pack/history/data-counts.json", '{\n  "test80-2024-01-jan-2tb7p.min-v2.v6.binpack|123|456": {"file": "test80-2024-01-jan-2tb7p.min-v2.v6.binpack", "positions": 1234567890, "kept_by_filter": 1100000000, "counted": "2026-12-20 12:30", "unique_estimate": 987654321, "hll": "x.hll"}\n}\n', 60)

# Overnight queue and a finished training run.
write("coach4/trainer/windows/queue.txt",
      "# notes\nnet  q1024-w30-sb160  1024  128  160  0.3\nnet  q1536-w30-sb80   1536  128  80   0.3\ntc 10+0.1\n", 2000)
write("coach4/trainer/windows/OVERNIGHT-RESULTS.txt",
      "Net               Train  Check  Games  Score   Elo            Verdict\n"
      "q1024-w30-sb160   188m   ok     1000   52.25%  +15.7 +/- 16.0  undecided at the cap\n"
      "q1536-w30-sb80    151m   ok     1000   53.00%  +20.9 +/- 15.4  undecided at the cap\n", 1100)
write("coach4/trainer/overnight/logs/q1536-w30-sb80-train.log",
      "\x1b[36msuperbatch 79\x1b[0m | time 8890s | running loss 0.003321\n"
      "\x1b[36msuperbatch 80\x1b[0m | time 9002s | running loss 0.003317\n", 1200)
(root / "coach4/trainer/checkpoints/q1536-w30-sb80-80").mkdir(parents=True, exist_ok=True)
print(root)

# Sample telemetry only. Never read the operator's data on CI.
import json
folder = root/"coach4-loop"
folder.mkdir(exist_ok=True)
(folder/"loop-status.json").write_text(json.dumps(dict(
    cycle=6, recipe={"name":"ft3-score"}, stage="train", phase="running",
    updatedUtc=time.strftime("%Y-%m-%dT%H:%M:%SZ",time.gmtime()),
    progress=dict(superbatch=5,superbatches=8,loss=0.0382), skippedStages=[],
    bestNet=r"G:\coach4\coach4\pack\nets\net-a7109845c620.bin",
    poolRows=3590000, actualShare=.03, passesPerRow=6.685767, freeGB=172.6, errors=[],
    lastResults=dict(match=dict(games=2840,elo=8.3,verdict="PASS: SPRT accepted H1"),
                     measure=dict(games=4000,elo=30.0,verdict="PASS: measured")))))
