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
   `coach4\pack\RUN_NET_VS_BEST_8s.cmd`. The first time it asks for the
   best net: give `checkpoints\coach4-768x256-40\quantised.bin`.

### Overnight queue

`trainer\windows\OVERNIGHT.cmd` (double-click) works through
`trainer\windows\queue.txt` with no questions: for each net it trains,
checks that Coach is within 2 cp of the rounded net and that `raw.bin`
matches bullet's float score, then plays the net against the best net so far
at 8+0.1 with the SPRT, at most 4,000 games. Only a net that passes the SPRT becomes the best,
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

`RUN_NET_VS_BEST_8s.cmd` (the usual one), `RUN_NET_VS_BEST_10s.cmd` and
`RUN_NET_VS_BEST_60s.cmd` play a new net
against the best net so far, both inside the same Coach engine, with the
3.x pack rules (fastchess, 8moves_v3, Hash 16, 18 games at once). An SPRT
(elo0 0, elo1 10, 5% error each way) stops the match as soon as it
decides, at most 4,000 games at 8+0.1 or 10+0.1 (1,500 at 60+0.6). The best net is kept in `pack\nets\` and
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

## Clock-lead (on by default since Dec 20)

`ClockLeadExtension` lets Coach think longer on a move when it is well ahead
on the clock (at least 1 s and 20% ahead, at least 5 s left, move 13 or
later, a timed go). Against itself it rarely acts, so it was measured in a
gauntlet: on and off each played Jackknife-2.0.0, Mantissa and Bit-Genie at
8+0.1 with the q1536 net, 4,002 games per version, the same openings. On beat
off by +14.3 +/- 13.0 Elo (Jackknife +15.9, Mantissa +22.1, Bit-Genie +4.4),
using 10.4 s per game against 9.6 s and extending on 45.7% of timed moves.
`run_clocklead_gauntlet.ps1` runs it again; a 60+0.6 not-worse check follows.
`setoption name ClockLeadExtension value false` gives the old clock.

## Elo history

`pack\history\ELO-HISTORY.txt` (not in git) logs every test that could add
Elo: each finished pack (nets, options, search tunes, calibration matches),
each promotion (by the overnight queue, by `run_net_vs_net.ps1`, or by
hand), and each calibration estimate. It starts with the best net now, the
latest calibration and the gains that were kept, then lists every test,
dropped ones included. `ELO-HISTORY.csv` beside it holds the same rows.
Earlier results come from `pack\elo-history-seed.csv`.

- Show it: `powershell -NoProfile -ExecutionPolicy Bypass -File G:\coach4\coach4\pack\elo_history.ps1 -Show`
- Add matches and calibrations already on the PC:
  `powershell -NoProfile -ExecutionPolicy Bypass -File G:\coach4\coach4\pack\elo_history.ps1 -Scan`
- Make a net the best by hand and log it: `elo_history.ps1 -Promote -Net`
  with the net file (writes `pack\BEST_NET.txt`).
- Mark a test kept or dropped later (for example after a merge):
  `elo_history.ps1 -Kept -Id` or `-Dropped -Id` with the match folder name.

## Training totals

`python coach4\pack\training_totals.py` lists every trained net from
`trainer\checkpoints` with its superbatches and positions processed
(superbatches x 6,104 x 16,384 = 100,007,936 per superbatch), the data it
used and which net is best, and writes `pack\history\TRAINING-TOTALS.csv`
and `.txt` (plus `.json` with the headline figures). `--count-data` also
counts each data file once with `coach4-trainer count`: positions that pass
the filter and, as a HyperLogLog estimate (+/- about 0.4%), how many of them
are different positions (pieces, side to move, castling, en passant). Each
file's estimator is kept in `history\hll-<file>.bin`, so a net's files or all
files together are estimated without reading the data again. Results are
cached in `history\data-counts.json`. Every net is trained
from scratch, so the best net's total is its own training. The overnight
queue records each net's data in `training-data.txt` in its final checkpoint
and refreshes the totals when it finishes.

## What a 4.0 release needs

Coach 3.1.0 is the current release, so 4.0 is measured against it. State on
2026-12-20: the version is 4.0.0 (`id name Coach 4.0.0`), clock-lead is on by
default, and the release net is q1536-w30-sb80 (`net-a7109845c620.bin`).
Nothing is tagged or published without Sir's OK.

1. **Clock-lead at 60+0.6: running.** `run_clocklead_gauntlet.ps1 -TC
   60+0.6 -GamesPerVersion 750 -ProbeGames 0`. It passes unless the results
   file says "ON IS WORSE".
2. **Strength against 3.1.0.** One fast pack (it stops early once clearly
   ahead):
   `cd /d G:\coach4 && powershell -NoProfile -ExecutionPolicy Bypass -File G:\coach4\coach4\pack\run_nnue_pack.ps1 -Net G:\coach4\coach4\trainer\overnight\nets\net-a7109845c620.bin -TC 10+0.1 -BaseTag v3.1.0`
3. **Real-net check.** `ks-merge/verify.py` with the release net, on Sir's
   PC (Python and python-chess are already there for the data generator):
   `cd /d G:\coach4 && (if not exist .release31\coach3 git worktree add --detach .release31 8be187e) && (if not exist .nnue-base\coach3 git worktree add --detach .nnue-base 55e345a64e5a71c7afec3404f0af2d9ab4700556) && set "COACH4_EXTRA_NETS=G:\coach4\coach4\trainer\overnight\nets\net-a7109845c620.bin" && python coach4\ks-merge\verify.py`
   It ends with `KS_MERGE {... "allIdentical": true ...}`.
4. **The release build.** `release/make_release.py` builds the PGO exe with
   the net inside (x86-64-v3, AVX2), checks it over UCI (name, built-in net,
   ClockLeadExtension on, 37 searches identical twice and identical to a
   plain build loading the same net file, a timed search) and writes the
   release folder with the exe, its SHA-256, LICENSE, THIRD_PARTY_NOTICES.md,
   the notes and RELEASE-RECORD.json:
   `cd /d G:\coach4 && python coach4\release\make_release.py --net G:\coach4\coach4\trainer\overnight\nets\net-a7109845c620.bin --out G:\nnue-data\release\Coach-4.0.0`
   PGO needs llvm-profdata (`rustup component add llvm-tools-preview`);
   `--no-pgo` builds without it.
5. **Release notes:** `release/Coach-4.0.0-release-notes.md`, with four
   results to fill in before the tag.
6. **Credits.** `coach3/THIRD_PARTY_NOTICES.md` lists the Leela test80 data
   (ODbL 1.0) with SHA-256; the release net used the January file only.
7. **Tag and publish** `v4.0.0` on coach4/nnue, with the exe and licences,
   as for 3.1.0, only with Sir's OK.

## Coach 4.0.1 (a newer net, same code)

Sir's rule (Dec 22-23): a 4.0.x release goes out when the best net beats the
last release's net by 30 Elo or more in one direct match, and his OK covers
the tag and release when it does.

1. **Release check**, every game played, nothing promoted:
   `cd /d G:\coach4 && powershell -NoProfile -ExecutionPolicy Bypass -File coach4\pack\run_net_vs_net.ps1 -Measure -New G:\coach4\coach4\pack\nets\net-686199f23f5d.bin -Old G:\coach4\coach4\pack\nets\net-a7109845c620.bin -TC 8+0.1`
2. **Build**, once no match or training runs (make_release.py refuses
   otherwise, and below the bar): the same PGO build and UCI checks as 4.0.0,
   with `--hidden 2048` and the check's SUMMARY.txt, which fills the measured
   result, the net's SHA-256 and the exe's SHA-256 into
   `release/Coach-4.0.1-release-notes.md`.
3. **Tag and publish** v4.0.1 on the commit in RELEASE-RECORD.json.

The 2048-wide net makes the exe about 0.8 MB larger (3.16 MB of net instead
of 2.37 MB); the checks are the same.

## Output buckets (the 5.0 net format, branch coach4/output-buckets)

A bucketed net keeps the same first layer but has 8 output rows instead of 1.
Coach picks the row by how many pieces are on the board, kings and pawns
included: bucket = (pieces - 2) / 4, so 2-5 pieces use row 0 and 30-32 use row 7.
This is bullet's own `MaterialCount<8>` rule, so trainer and engine agree by
construction. It lets the net value the same features differently in the
opening, the middlegame and the endgame, which is where Coach's nets are least
accurate (best net 17.7 off on Coach's own positions against 9.3 on Leela's).

File layout (little-endian i16): l0w[768][H] at QA 255, l0b[H], l1w[8][2H]
(bucket-major, side to move's half first) at QB, l1b[8] at QA*QB, then
`CoachOB=` + u16 QB + u16 buckets, zero-padded to 64 bytes. Today's single-output
files (`CoachQB=`) load and play exactly as before.

Train one with `--output-buckets 8` (trainer `train`, `eval`, `init`), or with
`night_train.ps1 -OutputBuckets 8`. A bucketed net is a new format, so it is a
5.0 net: `run_net_vs_net.ps1` measures and logs it against the best net but never
writes it into BEST_NET.txt (`-NoPromote`), because the 4.0.x engine, the codex
branches and the 4.0.x release check cannot load it.

Checked on Linux (Dec 25): all engine tests pass; single-output nets give the
same moves and node counts as coach4/nnue on 37 search jobs; for an 8-bucket net
the trainer's float output and Coach's eval agree within quantisation on 10
positions in 5 buckets (a wrong layout or bucket would be 70-90 cp off); the
extra cost is under 2% (net output 0.92-0.94 us per call against 0.98 us,
make+undo+net 574-591 ns against 563-570 ns, 2048 wide). Not checked here:
CUDA training and Windows.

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
