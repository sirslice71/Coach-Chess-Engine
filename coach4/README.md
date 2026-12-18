# Coach 4.0 NNUE

Branch `coach4/nnue`, started from tag `v3.0.0`. Coach 3.0 stays the
hand-written release; every net is tested against it.

| Folder | What it is |
| --- | --- |
| `trainer/` | bullet training program for the first net (needs an NVIDIA GPU) |
| `trainer/windows/` | `.cmd` scripts for Sir's PC, numbered in run order |
| `bullet-check/` | test tool: makes a net with bullet's own exporter and prints bullet's own integer score, so Coach can be checked against it (no GPU) |
| `../coach3/src/nnue.rs` | Coach's NNUE inference (feature `coach4-nnue`, off by default) |

## The first net

`(768 -> 256)x2 -> 1`, SCReLU, no input or output buckets. Quantised with
QA 255, QB 64, scale 400, the same as bullet's `simple` example.

- **Why this size.** It is the smallest net that is a clear step up from a
  hand-written evaluation, it trains quickly on an RTX 3080, and it is cheap
  for Coach to run. In a single-thread test here, Coach searched about 3 times
  as many positions per second with a 256 net as with its hand-written
  evaluation (random net, so a real net may differ a little). Coach reads the
  width from the file, so a 512 or 1024 net later needs no code change.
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

- Build with `--features coach3-corrhist,coach4-nnue`. The engine gets a UCI
  option `EvalFile` (empty by default = hand-written evaluation). Set it to a
  `quantised.bin` path to use a net, or `none` to go back.
- `--features coach3-corrhist,coach4-nnue-embed` with the environment variable
  `COACH4_EVALFILE` set to a `quantised.bin` builds the net into the exe
  (`EvalFile` default `<embedded>`).
- The UCI command `eval` prints the net's score (kept incrementally and
  recomputed from scratch, which must be equal) next to the hand-written one.
- The accumulators are updated on every make and undo (copy-make stack, null
  moves copy). Debug builds re-check them against a full recount after every
  move.
- Search keeps its v3.0.0 margins. They were tuned for the hand-written
  evaluation scale, so retuning them for the net is a later step.
- Without `coach4-nnue` the code is not compiled at all.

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
     Coach's integer score side by side; they should be within a few cp.
5. **Try it.** Either point a GUI's `EvalFile` at
   `checkpoints\coach4-768x256-40\quantised.bin` in an engine built with
   `coach4-nnue`, or run `7-build-coach-with-net.cmd checkpoints\coach4-768x256-40`
   for an exe with the net built in.
6. **Strength test.** Send the `quantised.bin` (or say where it is) and the
   1,500-game 10+0.1 pack against v3.0.0 can be built like the 3.x packs.
   Over 50% passes, 48-50% is a near miss (retest at 60+0.6), under 48% is
   rejected.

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
