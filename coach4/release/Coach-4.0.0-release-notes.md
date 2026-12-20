# Coach 4.0.0

<!-- DRAFT. Fill the four marked results before tagging, then delete this
comment. Nothing is tagged or published without Sir's OK.
  {{VS310}}   net vs Coach 3.1.0 pack (RUN_NNUE_VS_310_10s.cmd)
  {{CL60}}    clock-lead 60+0.6 not-worse check (GAUNTLET-RESULTS-60p06.txt)
  {{RATING}}  rating estimate and its margin
  {{EXE_SHA}} SHA-256 of Coach-4.0.0.exe (make_release.py prints it)
-->

Coach is a native Rust UCI chess engine by Sir Slice (USA), developed with AI
assistance. MIT licensed; built on cozy-chess's MIT bitboard and rules
library.

## Changes from 3.1.0

- **Neural-network evaluation (NNUE).** Coach now evaluates positions with a
  (768 -> 1536)x2 -> 1 network, built into the executable and on by default.
  The net was trained with bullet on Leela Chess Zero test80 data (see
  Credits).
- **The hand-written evaluation is still there.**
  `setoption name EvalFile value none` switches back to 3.1.0's evaluation,
  king safety included. `EvalFile` also takes the path to another net file.
- **Clock-lead extension, on by default.** When Coach is well ahead on the
  clock (at least 1 second and 20% ahead, at least 5 seconds left, move 13 or
  later), it spends a little more time on the move.
  `setoption name ClockLeadExtension value false` turns it off.
- Search settings are unchanged from 3.1.0. Two re-tunes for the net were
  tried and dropped (see below).

## Strength

| Test | Time control | Games | Result |
|---|---|---:|---|
| First net vs Coach 3.0.0 | 10+0.1 | 302 | 277 wins, 21 draws, 4 losses (95.2%) |
| Each later net vs the best net before it | 10+0.1 | up to 1,000 | +77 Elo (1,024 wide), then +20.9 ± 15.4 (1,536 wide, this release; undecided at the 1,000-game cap, 99.6% likely better, kept by hand) |
| This release vs Coach 3.1.0 | {{VS310}} |  |  |
| Clock-lead on vs off, against Jackknife 2.0.0, Mantissa and Bit-Genie | 8+0.1 | 4,002 per version | +14.3 ± 13.0 Elo |
| Clock-lead on vs off, same opponents | 60+0.6 | 750 per version | {{CL60}} |

Rating estimate: {{RATING}}. This is an estimate from Sir's own matches
against engines with CCRL Blitz ratings, not an official CCRL rating.

## Tried and not included

- Search re-tune for the net (17 settings): -2.1 ± 12.9 Elo at 10+0.1,
  dropped.
- Three-setting search test: -0.8 ± 7.9 Elo at 8+0.1 over 4,000 games,
  dropped.
- Self-play training data scored by Stockfish 19 is being prepared for a
  later version. This release's net uses only Leela data.

## Download and use

Coach-4.0.0.exe is a Windows 64-bit PGO build for x86-64-v3 CPUs (AVX2, as
in 3.1.0). The net is inside the executable, so no extra file is needed.
Select it as a UCI engine in your chess GUI.

SHA-256: {{EXE_SHA}}

## Credits

- The net was trained with bullet (MIT, https://github.com/jw1912/bullet).
- Training data: Leela Chess Zero test80 training data in Stockfish binpack
  form, made available under the Open Database License (ODbL 1.0,
  https://opendatacommons.org/licenses/odbl/1-0/). File used for this net:
  `test80-2024-01-jan-2tb7p.min-v2.v6.binpack`, SHA-256
  `8278a51bfb9de55d64b59b025fae99f75cc4aa311fe7e1fd17a6c5bf66c1d7d3`.
  The net is trained weights, not a copy of the database.
- Release net: `net-a7109845c620.bin`, SHA-256
  `a7109845c620f5dce797ecf2dc71b2fe0d9403494efaaf23df4a9bf050e43d99`.
- cozy-chess (MIT) for move generation, as in 3.x.
- Thanks to Shallow Blue v2.0.0 for extensive early testing:
  https://github.com/GunshipPenguin/shallow-blue .
