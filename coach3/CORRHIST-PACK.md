# Correction History Pack: Coach 3 Corrhist vs Baseline

The first deliberate strength change after full parity. The user chose it on
2026-12-17 (Muse's research item A1, pawn correction history first, one change
per test).

## How to run it

1. Download the `coach3-pack-engines` zip from the CI run and unzip it into
   its own folder.
2. Double-click `RUN_CORRHIST_PACK.cmd`, or from PowerShell in that folder run
   `powershell -NoProfile -ExecutionPolicy Bypass -File .\run_corrhist_pack.ps1`.
3. The script looks for `fastchess.exe` and `8moves_v3.pgn` next to the folder
   and in Desktop, Downloads and Documents, and asks for the path if it can't
   find them (or pass `-FastChess <path> -Book <path>`).
4. It plays 2 games first and prints the first `go` command, which should show
   `wtime 10100`, then waits for Enter before the 1,500 games. Use
   `-Concurrency N` to change the 18 games at once.
5. Results go to `matches\corrhist_vs_baseline_10p01` (`games.pgn`,
   `match.log`, `SUMMARY.txt` with the pass/retest/reject verdict). Running the
   script again resumes a stopped match.

## The two engines

Both are `coach2-uci` builds with profile-guided optimisation at x86-64-v3
(AVX2: Intel from 2013, any AMD Ryzen). CI builds both on every push and keeps
them as the `coach3-pack-engines` artifact; `SOURCE-COMMIT.txt` names the
commit.

- `coach3-baseline-v3.exe`: the default build. It plays exactly like ac18203
  (CI runs the strict parity gates on this very binary).
- `coach3-corrhist-v3.exe`: the same source with feature `coach3-corrhist`.
  The only difference is pawn-structure correction history.

To build them yourself instead, from `coach3` (needs
`rustup component add llvm-tools-preview`):

```powershell
python scripts/build_pgo.py --cpu x86-64-v3              # target\pgo-use\release\coach2-uci.exe
python scripts/build_pgo.py --cpu x86-64-v3 --corrhist   # target\pgo-corrhist-use\release\coach2-uci.exe
```

## What correction history does

After each node's search, the gap between the search score and the raw static
evaluation is folded into a 2 x 16,384 table keyed by side to move and a hash
of both sides' pawns (moving average, weight min(depth + 1, 16) of 256,
stored to 1/256 cp, each entry capped at +/-64 cp). Every later static
evaluation with the same pawn structure adds the entry back, so reverse
futility, razoring, null move, late-move pruning and the quiescence stand-pat
read a corrected evaluation. No update in check, in singular-extension
searches, after a capture or promotion best move, on mate scores, or when the
bound shows the static evaluation was not refuted. The table persists across
the moves of a game and is cleared by `ucinewgame`. Code:
`src/coach2_search/corrhist.rs`.

## Match settings (the user's pack rules)

- Candidate `coach3-corrhist-v3.exe`, reference `coach3-baseline-v3.exe`.
- fastchess, `tc=10+0.1`, 750 opening pairs (1,500 games), each opening played
  with both colours, the 8moves_v3 book, Hash 16, `OpeningVariety=false` on
  both engines (the pack runner adds it).
- Check the first `go wtime` before the full pack runs.
- Accept if the candidate scores above 50% at the 1,500-game cap; 48 to 50% is
  a near miss, retested once; below 48% is rejected.
- Not a time-management test; Codex's time-management work is separate.

## Local checks before the pack

On the 37 committed search jobs at fixed depth, corrhist searches 16.7% more
nodes and changes the best move in 2 of 37 jobs (fixed depth is not a strength
measure). In 24 openings played in one game sequence at depth 10 it completes
normally; carrying the table between moves changes 5 of 24 moves compared
with clearing it every move.
