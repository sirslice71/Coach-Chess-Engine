# Time-Management Pack: TimeManagerV2 On vs Off

The second strength test after full parity. Correction history passed the
first pack (51.93%, 1,500 games at 10+0.1) and the user made it standard in the
match build on 2026-12-17. This pack tests Codex's TimeManagerV2 (merged from
codex/coach3-time-mgmt a296ff7) on top of it.

## How to run it

1. Download the `coach3-tm2-pack` zip from the CI run and unzip it into its
   own folder.
2. Double-click `RUN_TM2_PACK_10s.cmd` for the main test at 10+0.1. After it,
   `RUN_TM2_PACK_60s.cmd` runs the slower check at 60+0.6 (about six times as
   long).
3. The script looks for `fastchess.exe` and `8moves_v3.pgn` next to the folder
   and in Desktop, Downloads and Documents, and asks for the path if it can't
   find them (or pass `-FastChess <path> -Book <path>`).
4. It plays 2 games first and prints the first `go` command, which should show
   `wtime 10100` at 10+0.1 (`wtime 60600` at 60+0.6), then waits for Enter.
   Use `-Concurrency N` to change the 18 games at once.
5. Results go to `matches\tm2_vs_corrhist_10p01` (or `_60p06`): `games.pgn`,
   `match.log` and `SUMMARY.txt` with the verdict. Running the same launcher
   again resumes a stopped match.

## The engine

One binary, `coach3-v3.exe`: `coach2-uci` with feature `coach3-corrhist`,
profile-guided optimisation at x86-64-v3 (AVX2). The candidate sets
`TimeManagerV2=true`, the baseline `TimeManagerV2=false`; nothing else
differs. CI checks the plain parity build of the same source against every
strict Coach 2 gate, and smoke-tests this binary with TimeManagerV2 on.

TimeManagerV2 (Codex, Muse research item A4): when the best root move has
taken most of the root nodes (90% or more) it stops at 0.75 of the soft limit;
at 50% or less it allows 1.15 of it; a score drop of 50 cp between iterations
adds 25% (capped at +50%). Soft targets stay within 95% of the unchanged hard
limit. Fixed depth and movetime searches are unchanged.

## Match settings and verdict

- fastchess, 750 opening pairs (1,500 games), each opening with both colours,
  8moves_v3 book in random order, Hash 16, `OpeningVariety=false` on both.
- Accept if TimeManagerV2 on scores above 50% at the 1,500-game cap; 48 to 50%
  is a near miss, retested once; below 48% is rejected. The 60+0.6 run checks
  that the result holds where clock use matters more.
