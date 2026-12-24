# Coach 4.0.1

Coach is a native Rust UCI chess engine by Sir Slice (USA), developed with AI
assistance. MIT licensed; built on cozy-chess's MIT bitboard and rules
library.

## Changes from 4.0.0

- **A new, wider net.** The built-in net is now (768 -> 2048)x2 -> 1, up
  from 1536, trained for 320 superbatches on two months of Leela Chess Zero
  test80 data instead of one (see Credits).
- **Nothing else changed.** The search, the time management (clock-lead
  extension on by default) and the UCI options are the same as in 4.0.0.
  `setoption name EvalFile value none` still switches to the hand-written
  evaluation, and `EvalFile` still takes the path to another net file.

## Strength

| Test | Time control | Games | Result |
|---|---|---:|---|
| This release's net vs 4.0.0's net, same engine | 8+0.1 | {{CHECK_GAMES}} | {{CHECK_ELO}} Elo (score {{CHECK_SCORE}}) |

Every game of this match was played, with no early stop, so the figure
measures the gap. Coach releases a 4.0.x version when a new net beats the
last release's net by at least 30 Elo in one such direct match.

On the way, each net that became the best had to beat the best net before it
at 8+0.1 over up to 4,000 games:

| Net | Result against the best net before it |
|---|---|
| 1536 wide, two months, 160 superbatches | +9.8 ± 7.9 |
| The same net, briefly retrained with 3% self-play positions scored by Stockfish 19 | +12.1 ± 9.0 |
| 2048 wide, two months, 320 superbatches (this release) | +9.1 ± 8.0 |

## Tried and not included

- A 2048-wide net trained half as long: +1.9 ± 8.1, not kept.
- Retraining with a larger self-play share (6%): -3.2 ± 8.0, not kept.
- The 3% self-play retraining applied to the 2048-wide net: -6.3 ± 10.1, not
  kept. This release's net uses only Leela data.

## Download and use

Coach-4.0.1.exe is a Windows 64-bit PGO build for x86-64-v3 CPUs (AVX2, as
in 4.0.0). The net is inside the executable, so no extra file is needed.
Select it as a UCI engine in your chess GUI.

SHA-256: `{{EXE_SHA}}`

Built from commit {{COMMIT}}. Before release the exe was checked to report
Coach 4.0.1, load its built-in 2048-wide net, give identical answers on 37
fixed searches twice in a row and match a plain build loading the same net
file.

## Credits

- The net was trained with bullet (MIT, https://github.com/jw1912/bullet).
- Training data: Leela Chess Zero test80 training data in Stockfish binpack
  form, made available under the Open Database License (ODbL 1.0,
  https://opendatacommons.org/licenses/odbl/1-0/). Files used for this net:
  `test80-2024-01-jan-2tb7p.min-v2.v6.binpack`, SHA-256
  `8278a51bfb9de55d64b59b025fae99f75cc4aa311fe7e1fd17a6c5bf66c1d7d3`, and
  `test80-2024-02-feb-2tb7p.min-v2.v6.binpack`, SHA-256
  `34170e4af1f66c0302888a9d1b45774c842a574d2cda88b660aa96674fd022a7`.
  The net is trained weights, not a copy of the database.
- Release net: `{{NET_FILE}}`, SHA-256 `{{NET_SHA}}`.
- cozy-chess (MIT) for move generation, as in 3.x and 4.0.0.
- Thanks to Shallow Blue v2.0.0 for extensive early testing:
  https://github.com/GunshipPenguin/shallow-blue .
