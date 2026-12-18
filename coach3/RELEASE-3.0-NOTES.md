# Coach 3.0.0

Coach 3.0.0 is Coach rewritten in Rust. It is a faithful port of Coach 2.0.0
(evaluation, search, clock policy and UCI behaviour, held to Coach 2.0.0's
outputs by strict parity checks in CI), plus one measured strength gain:
pawn correction history.

## Measured results

| Test | Result |
| --- | --- |
| Pawn correction history vs the port without it, 10 seconds + 0.1 | 1,500 games: **51.93%**, about +13 Elo; kept as standard |
| Rust port vs released Coach 2.0.0, 48-game check | 39 wins, 3 losses, 6 draws |
| Speed vs Coach 2.0.0 | about 11 times faster, about 3.5 to 4 plies deeper in the same time |

The 48-game check is small and against Coach's own predecessor, so it is not
a rating claim.

## What's in it

- The full Coach 2.0.0 engine, ported to Rust, with OpeningVariety and the
  draw-handling fixes.
- Pawn correction history, on by default.
- TimeManagerV2 is included but off (`setoption name TimeManagerV2 value true`
  turns it on). It scored 49.50% at 10+0.1 and 48.63% at 60+0.6, so it is
  not used by default.
- Profile-guided (PGO) build for x86-64-v3: needs a PC with AVX2 (Intel
  Haswell from about 2013, AMD Zen, or newer).

## Coming next

King safety, non-pawn correction history and better clock use are being
tested for Coach 3.1. A neural-network evaluation (NNUE) is planned for
Coach 4.0.

## Files

- `Coach-3.0.0.exe` (Windows x64 UCI engine, x86-64-v3 PGO build)

Coach 3 uses the cozy-chess library (MIT licence).
