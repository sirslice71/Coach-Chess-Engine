# Coach 4.0 NNUE

Branch `coach4/nnue`, started from tag `v3.0.0`. Coach 3.0 stays the
hand-written release; every net is tested against it.

| Folder | What it is |
| --- | --- |
| `trainer/` | bullet training program (needs an NVIDIA GPU); the width and output rounding are set in `windows/settings.cmd` |
| `trainer/windows/` | `.cmd` scripts for Sir's PC, numbered in run order, and `OVERNIGHT.cmd` with `queue.txt` |
| `pack/` | packs: a net against v3.0.0 or v3.1.0 (`RUN_NNUE_*.cmd`), a new net against the best net so far (`RUN_NET_VS_BEST_*.cmd`), and calibration against rated engines (`RUN_CALIBRATION*.cmd`) |
| `tools/make_test_net.py` | writes a hand-made material-only net for speed and build tests |
| `bullet-check/` | test tool: makes a net with bullet's own exporter and prints bullet's own integer score, so Coach can be checked against it (no GPU) |
| `../coach3/src/nnue.rs` | Coach's NNUE inference (feature `coach4-nnue`, off by default) |

## The first net

`(768 -> 256)x2 -> 1`, SCReLU, no input or output buckets. Quantised with
QA 255, QB 64, scale 400, the same as bullet's `simple` example.

- **Why this size.** It is the smallest net that is a clear step up from a
  hand-written evaluation, it trains quickly on an RTX 3080, and it is cheap
  for Coach to run (see Speed below). Coach reads the width from the file, so
  a 512 or 1024 net later needs no code change.
- **Data.** Leela `test80` January 2024 binpack (Stockfish binpack format,
  ODbL). Positions are skipped if they are before move 8 (ply 16), in check,
  with a score past 10000, or whose best move is a capture or special move
  (bullet's standard filter).
- **Target.** 0.3 game result + 0.7 engine score (`--wdl 0.3`).
- **Length.** 40 superbatches of 6104 x 16384 positions, about 4 billion
  positions. The file is about 9 GB, so the trainer reads it several times.
- **Learning rate.** AdamW, 0.001 falling on a cosine curve to 0.001 x 0.3^5.
  Weights are clipped to +-1.98, so no quantised output weight can pass 127.
- **Training time.** Not known until the smoke run (`3-smoke.cmd`) shows
  positions per second on your PC. Multiply: 4 billion / that rate.

bullet is pinned to commit `d8a6bee` (2026-11-27). The export format in
`trainer/src/main.rs` and the reader in `coach3/src/nnue.rs` must change
together.

## How Coach uses a net

- Build with `--features coach3-corrhist,coach4-nnue,coach3-king-safety`
  (pawn correction history and king safety are also the crate's defaults, as
  in 3.1.0). The engine gets a UCI option `EvalFile` (empty by default =
  hand-written evaluation, which is then 3.1.0's, with king safety). Set it
  to a `quantised.bin` path to use a net, or `none` to go back. A build
  without `coach3-king-safety` (with `--no-default-features`) falls back to
  3.1.0's evaluation with king safety off.
- `--features coach3-corrhist,coach4-nnue-embed,coach3-king-safety` with the
  environment variable `COACH4_EVALFILE` set to a `quantised.bin` builds the
  net into the exe (`EvalFile` default `<embedded>`).
- The UCI command `eval` prints the net's score (kept incrementally and
  recomputed from scratch, which must be equal) next to the hand-written one.
- The accumulators are updated on every make and undo (copy-make stack, null
  moves copy). Debug builds re-check them against a full recount after every
  move.
- Search keeps its v3.0.0 margins. They were tuned for the hand-written
  evaluation scale, so retuning them for the net is a later step.
- Without `coach4-nnue` the code is not compiled at all.

## Speed (Dec 18, one thread, x86-64-v3)

Cost per call, on 24,778 positions from random games
(`coach4-nnue-bench`):

| Work | Time |
| --- | --- |
| Hand-written evaluation | about 290 ns |
| Net output from the kept accumulators | about 80 ns |
| Net accumulator update, one quiet move | about 36 ns |
| Net from scratch | about 290 ns |

So a node costs less with the net than with the hand-written evaluation.
In search, with the hand-made test net from `tools/make_test_net.py`
(realistic score sizes), the PGO match build searched 803k positions per
second against 674k with the hand-written evaluation in the same exe.

An earlier note said "about 3 times as fast" with a random net. That was not
real: random nets give huge or flat scores, which change the search tree
(far more or far fewer cutoffs), so nodes per second swing from a third to
double. Only nets with realistic scores give a fair speed figure.

The crate forbids `unsafe` code, so there are no hand-written AVX2
intrinsics. The hot loops are written so the compiler vectorises them: the
output uses 16-bit multiplies with 32-bit pair sums (`vpmaddwd`, exact
because bullet's clipping keeps every output weight within 127), and each
accumulator update is one fused pass. The x86-64-v3 build (the release
level) uses AVX2 for both; other CPU levels get the same results more
slowly. A unit test checks the fast output against the plain sum, including
the overflow worst case. Allowing `unsafe` for hand-written intrinsics is a
project decision and would only be worth it for much wider nets.

## Builds

- Match build with a net built in (PGO, like the 3.0 release):
  `python scripts/build_pgo.py --cpu x86-64-v3 --nnue C:\path\quantised.bin`
  in `coach3`. The UCI training run then profiles the net's code too, and
  `target/pgo-nnue-build.json` records the net's SHA-256.
- The pack builds both engines without PGO, the same way, so the only
  difference between them is the net.

## What was checked (Dec 18)

- Coach's integer score equals bullet's own integer score exactly on 22 test
  positions, and on 6,897 positions reached by random games from them (two
  random nets, one with weights pushed to the clipping limit).
- Incremental accumulators equal a full recount on more than 28,000
  positions, including castling, en passant, promotions, captures, undo and
  null moves. Four unit tests cover this, plus mirror symmetry and file
  parsing.
- Default build: all 146 library tests pass, clippy is clean for
  `coach2-search`, `coach3-corrhist` and both with `coach4-nnue`, and search
  output at depth 11 on 22 positions is identical to v3.0.0 (same nodes,
  scores and moves), with `coach4-nnue` built in but no net loaded too.
- Not checked here: training itself (bullet has no CPU training backend), the
  CUDA build, and bullet's float `eval` against Coach for a trained net. Step 6
  below does that on your PC.

## Step by step on your PC

1. **Install** (once). Each is yours to install.
   - Visual Studio Build Tools with "Desktop development with C++" (Rust needs
     its linker).
   - Rust from https://rustup.rs (default choices).
   - NVIDIA CUDA Toolkit 12.x or newer, with a current driver. It sets
     `CUDA_PATH`. Open a new Command Prompt afterwards.
2. **Get the branch.** In your Coach folder: `git fetch` then
   `git checkout coach4/nnue`.
3. **Data.** The unpacked binpack goes in `C:\nnue-data\`. If its file name
   differs from the one in `coach4\trainer\windows\settings.cmd`, edit that
   line.
4. In `coach4\trainer\windows\`, run in order:
   - `0-check-setup.cmd`: shows anything missing.
   - `1-build.cmd`: builds the trainer (first time downloads bullet).
   - `2-count.cmd`: confirms the data file reads (CPU, a few minutes).
   - `3-smoke.cmd`: one superbatch; note the positions per second.
   - `4-train.cmd`: the full run. Ctrl+C is safe; `5-resume.cmd 20` carries
     on from checkpoint 20.
   - `6-check-net.cmd checkpoints\coach4-768x256-40`: bullet's float score and
     Coach's integer score side by side. They differ by rounding to the
     integer file: up to 25 cp in the middlegame on the first net.
   - `8-quant-report.cmd checkpoints\coach4-768x256-40`: splits that gap into
     first-layer rounding and output-layer rounding, and checks that Coach
     equals the rounded float net (it should, to within 2 cp).
5. **Try it.** Either point a GUI's `EvalFile` at
   `checkpoints\coach4-768x256-40\quantised.bin` in an engine built with
   `coach4-nnue`, or run `7-build-coach-with-net.cmd checkpoints\coach4-768x256-40`
   for an exe with the net built in.
6. **Strength test.** Drag `quantised.bin` onto
   `coach4\pack\RUN_NNUE_PACK_10s.cmd`. It builds Coach with the net support
   and Coach v3.0.0 (from the tag) the same way, checks the net loads, then
   plays 1,500 games at 10+0.1, 18 at once, with fastchess and 8moves_v3 like
   the 3.x packs. Over 50% passes, 48-50% is a near miss (run
   `RUN_NNUE_PACK_60s.cmd` the same way), under 48% is rejected. A stopped
   run resumes when you run it again with the same net.

## First result

The first net (`coach4-768x256-40`, 40 superbatches, 11.5 minutes on the
RTX 3080) scored 277 wins, 4 losses and 21 draws against v3.0.0 at 10+0.1
(95.2% over 302 games, stopped early). Its bullet float score and Coach's
integer score differ by 11.4 cp on average, all of it rounding (Coach is
within 0.91 cp of the rounded float net).

## The next net

`settings.cmd` now trains a 512-wide net whose output layer is rounded twice
as finely: `HIDDEN=512`, `QB=128`, `L1CLIP=0.99` (net name
`coach4-768x512-q128`). The 0.99 clip keeps every rounded output weight at
127 or less, so Coach keeps its fast output code. The trainer writes the
tag `CoachQB=` and QB into the file, and Coach reads it; a file without the
tag (the first net) is read with QB 64. Set `HIDDEN=256` to test the finer
rounding alone. A resumed run must keep the values it started with.

On Sir's PC (`G:\coach4`, branch `coach4/nnue`):

1. `git pull`
2. In `coach4\trainer\windows`: `1-build.cmd`, then `4-train.cmd`
   (about twice the first net's time).
3. `6-check-net.cmd checkpoints\coach4-768x512-q128-40` and
   `8-quant-report.cmd checkpoints\coach4-768x512-q128-40`: Coach should be
   within 2 cp of the rounded net, and the output-layer gap about half the
   first net's.
4. Drag `checkpoints\coach4-768x512-q128-40\quantised.bin` onto
   `coach4\pack\RUN_NET_VS_BEST_10s.cmd`. The first time it asks for the
   best net: give `checkpoints\coach4-768x256-40\quantised.bin`.

### Overnight queue

`trainer\windows\OVERNIGHT.cmd` (double-click) works through
`trainer\windows\queue.txt` with no questions: for each net it trains,
checks that Coach is within 2 cp of the rounded net and that `raw.bin`
matches bullet's float score, then plays the net against the best net so far
at 10+0.1 with the SPRT. Only a net that passes the SPRT becomes the best,
so later nets face it; one that reaches the game limit undecided changes
nothing. Results go to `trainer\windows\OVERNIGHT-RESULTS.txt` (one row per
net: training minutes, check, rounding gap, games, score, Elo, games lost on
time or by a crash, verdict, whether it became the best).

- It keeps the PC awake while it runs and lets it sleep again after.
- Training and its own matches wait until no other fastchess is running
  (`train_beside_match yes` in `queue.txt` lets training run beside one).
  It never writes to `coach4\pack`: its engine, nets, best net and matches
  are in `trainer\overnight\`. It starts from the newer of its own
  `BEST_NET.txt` and `pack\BEST_NET.txt`, else the newest net that passed a
  net-against-net pack, else the first net.
- Run it again after a stop: finished nets are skipped, training resumes
  from the newest checkpoint and a match resumes where it stopped, if its
  engine, nets, tc, max_pairs and sprt are unchanged. Otherwise the match
  starts again and the old games are kept beside it as `...-old-<time>`.
- A net that hits an error, or a bad line in `queue.txt`, is reported and
  the queue goes on.
- `OVERNIGHT.cmd check` builds everything and checks the setup without
  starting. `SCHEDULE_OVERNIGHT.cmd 23:00` starts it once at 23:00 (the PC
  must be on and signed in).
- `stop_new_after 07:00` in `queue.txt`: no new net starts after 07:00.

The first night (Dec 18) trained two 512 nets of 160 superbatches (WDL 0.3
and 0.5) and a 1024 net of 80 superbatches; the 1024 net became the best,
+77 Elo over the best net before it (388 games, SPRT H1, 10+0.1).

Default queue now: that 1024 net trained twice as long (160 superbatches),
then a 1536 net of 80 superbatches, both WDL 0.3. A 1536 net searches more
slowly, so it has to win on strength per position. At 18 games at once, a
match takes a few minutes when the SPRT decides early and about 25 minutes
at its 1,000-game limit.

**Longer runs on one data file.** More superbatches read the same file more
times (40 superbatches is roughly one pass over the January file; 160 about
four, an estimate). That still helps, with smaller gains each pass; a second
month helps more.

**A second Leela month.** Unpack it next to the first in `G:\nnue-data`,
then add a net line whose data is both files joined with `+` (an example is
in `queue.txt`). The trainer reads them one after the other each pass and
mixes positions within a 4 GB buffer; no separate mixing step is needed.
Add the new file's name and SHA-256 to the release credits.

### Net against net

`RUN_NET_VS_BEST_10s.cmd` and `RUN_NET_VS_BEST_60s.cmd` play a new net
against the best net so far, both inside the same Coach engine, with the
3.x pack rules (fastchess, 8moves_v3, Hash 16, 18 games at once). An SPRT
(elo0 0, elo1 10, 5% error each way) stops the match as soon as it
decides, at most 1,500 games. The best net is kept in `pack\nets\` and
named in `pack\BEST_NET.txt`; after a pass against the best net the script
offers to make the new net the best.

Every pack's `SUMMARY.txt` ends with the games lost on time or by a crash,
for each engine. More than 1% of games means the PC was too busy for that
many games at once. A stopped pack resumes only with the same engines, nets,
time control, game limit and SPRT (saved in `settings.txt` in its folder);
otherwise the old games are kept as `...-old-<time>` and a new run starts.
A resumed pack uses the current number of games at once.

## Calibration against rated engines

`pack\RUN_CALIBRATION.cmd` plays Coach with its best net (the newer of
`trainer\overnight\BEST_NET.txt` and `pack\BEST_NET.txt`) against
open-source engines with CCRL Blitz ratings, weakest first, 200 games each at
10+0.1, 1 thread and Hash 16 for everyone, 8moves_v3, unattended and
resumable. Once Coach scores under 10% against one, the stronger ones are
skipped; the two optional ones play only if Coach scored over 50% against
the engine before. Opponents are in `pack\engines.txt`; unzip each into its
own folder under `coach4\engines\`:

| Engine | CCRL Blitz | Licence | File |
| --- | --- | --- | --- |
| Blunder 5.0.0 | 2080 | MIT | `blunder-5.0.0.zip` (github.com/deanmchris/blunder, tag v5.0.0) |
| Blunder 7.2.0 | 2425 | MIT | `blunder-7.2.0.zip` (tag v7.2.0) |
| Blunder 7.6.0 | 2631 | MIT | `blunder-7.6.0.zip` (tag v7.6.0) |
| byte-knight 4.0.0 | 2862 | GPL-3.0 | `byte-knight-v4.0.0-x86_64-pc-windows-msvc.exe` (github.com/ptsouchlos/byte-knight, tag v4.0.0) |
| Bit-Genie 9 | 3087 | GPL-3.0 | `Bit-Genie-9-modern.exe` (github.com/Aryan1508/Bit-Genie, tag v9) |
| Mantissa 3.7.2 (optional) | 3312 | see its repository | `mantissa-3.7.2-windows-avx2.exe` (github.com/jtheardw/mantissa, tag v3.7.2); replaces Simbelmyne 1.10.0, which made illegal moves here |
| Leorik 3.2 (off) | 3489 | MIT | `Leorik.3.2.Windows.zip` (github.com/lithander/Leorik, tag 3.2); off since a loose exe lost every game here |

Blunder's ratings are from its README's CCRL Blitz table; the others are
from the CCRL Blitz list of 2026-12-12.

`pack\calibration\CALIBRATION-RESULTS-10p01.txt` gets the score and Elo
difference against each engine and a combined estimate with a 95% interval
(maximum likelihood over the finished matches). A match is listed but left
out when it stopped early, when Coach scored above 97% or below 3%, or when
the opponent lost games by a crash, a stall, an illegal move, or on time in
over 2% of games (from games.pgn). About 30 minutes at 18 games
at once; `RUN_CALIBRATION_60s.cmd` runs 60+0.6 (about 3 hours), closer to
CCRL's 2'+1". The estimate is on this PC at a faster control than CCRL, so
allow about 50 to 100 Elo either way beyond the interval. CCRL ratings are
not Lichess ratings; Lichess bot ratings are on their own scale.

## Search re-tune (branch coach4/search-tune)

Coach's search settings (pruning margins, reductions, the aspiration window)
were set by hand for the 3.x evaluation. The re-tune build (feature
`coach4-tune`) makes 17 of them UCI options `Tune_*`; at their defaults it
plays exactly like coach4/nnue (`coach4/search-tune/parity.py`). Normal
builds don't have the options.

1. `pack\RUN_SEARCH_TUNE.cmd`: builds the re-tune engine and the tuner
   (`coach4/spsa`, SPSA as in Fishtest) and plays about 40,000 games at
   8+0.08 with the best net, 18 at once, roughly 10 hours. It waits while a
   fastchess match or a training run is going, saves after every round, and
   carries on when run again. Run again, it carries on an unfinished tune
   with that tune's own net, and refuses to carry on if the engine build,
   net, book, games, pairs, time control or setting table changed since the
   run started, so don't pull new code mid-run. A round that a crash or
   stall cuts short is played again. Results, with games lost on time or by
   a crash: `pack\search-tune\run-<net>\TUNE-RESULTS.txt`.
2. `pack\RUN_TUNE_CHECK_8s.cmd`, once the tuner has printed "Finished": the
   tuned settings against today's, same engine and net, SPRT 0 to 10
   normalized Elo, up to 4,000 games at 8+0.1 (1,500 at 60+0.6); undecided
   at the cap is not a pass, and any game Coach loses on time is flagged.
   It refuses an unfinished tune, first checks the clock (the first go shows
   wtime 8100 at 8+0.1, 60600 at 60+0.6; saved in `clock-check.txt`),
   then `RUN_TUNE_CHECK_60s.cmd` if it passes.
   One setting is nearly idle: HISTORY_MAX_BONUS caps the history bonus at
   depth squared, so it only acts where the remaining depth is at least its
   square root (20 at the default 400). Above about 200 its tuned value is
   mostly noise; keep 400 unless the tune brought it well down.
   `coach4/search-tune/tune_probe.py <re-tune exe>` checks that every
   setting changes the search (CI runs it; it needs only Python).
3. Only after both pass, and with Sir's OK, the tuned values become the
   defaults on coach4/nnue: TUNE-RESULTS.txt ends with a ready `PARAMS`
   table for `coach3/src/coach2_search/tune.rs`, the one place to change
   (the `defaults` and the LMR table are built from it).

## What a 4.0 release needs

Coach 3.1.0 is the current release, so 4.0 is measured against it.

1. **The release net.** The best net after the net-against-net packs.
2. **3.1.0's king safety: done.** Merged on 2026-12-19 as the
   `coach3-king-safety` feature (UCI option `KingSafety`, on by default),
   used only when no net is loaded. With no net, search output equals
   3.1.0's; with a net it equals the branch before the merge, and KingSafety
   changes nothing (see `ks-merge/HANDOFF.md`). The PGO `--nnue` build
   includes it; a plain build needs
   `--features coach3-corrhist,coach4-nnue,coach3-king-safety`.
3. **Strength against 3.1.0.** Drag the release net onto
   `pack\RUN_NNUE_VS_310_10s.cmd`, then `RUN_NNUE_VS_310_60s.cmd`: 1,500
   games each, over 50% to pass.
4. **The release build.** `python coach3\scripts\build_pgo.py --cpu x86-64-v3
   --nnue <net>` builds the exe with the net inside and on by default
   (`EvalFile none` switches to the hand-written evaluation), and records
   the net's SHA-256. The version becomes 4.0.0. x86-64-v3 needs a CPU with
   AVX2, as the 3.x release builds do.
5. **Credits.** `THIRD_PARTY_NOTICES.md` gets the training data: Leela Chess
   Zero test80 data, ODbL 1.0, file
   `test80-2024-01-jan-2tb7p.min-v2.v6.binpack`, SHA-256
   `8278a51bfb9de55d64b59b025fae99f75cc4aa311fe7e1fd17a6c5bf66c1d7d3`, plus
   every later data file. bullet (MIT) trained the net.
6. **Release notes, tag and publish** as for 3.1.0, with Sir's OK before the
   tag.

Retuning search margins for the net is not needed for 4.0; it can be 4.1.

## After the first net

1. Retune the search margins (futility, razoring, aspiration) for the net's
   score scale.
2. Wider hidden layer: 512, then 1024, same data.
3. Output buckets (8, by piece count).
4. King input buckets (mirrored, 4 to 10 buckets).
5. More data: more test80 months, interleaved and shuffled with
   `bullet-utils`.
6. Rescore positions with Coach's own search (self-play) for a fully
   Coach-trained net later.
7. Release: credit the data under ODbL in `THIRD_PARTY_NOTICES.md` with the
   exact file names and their SHA-256.

## Licences

bullet is MIT. The training data is ODbL: shipping a net trained on it needs
a credit line naming the dataset. No data is stored in this repository.
