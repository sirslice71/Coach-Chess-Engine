# Coach 2.0.0

Coach 2.0.0 is a major strength release. Search speed, search, evaluation and
time management were rebuilt step by step on top of Coach 1.0.1, and every
playing change was kept only after passing its own match test (fastchess SPRT,
colour-swapped openings from `8moves_v3.pgn`).

## Measured strength

| Test | Result |
| --- | --- |
| Head-to-head vs Coach 1.0.1, 2 minutes + 1 second (build before stopperfix) | 1,500 games: 1313 wins, 60 losses, 127 draws (91.8%), **+418.8 +/- 26.3 Elo**; 0 time losses, illegal moves or crashes |
| Outside-engine gauntlet, 2 minutes + 1 second (interim 2.0 build) | 1,200 games vs Pigeon 1.5.1, Reckless 0.1.0 and Shallow Blue 2.0.0: 54.1%, estimated **about 1800 +/- 19** on the CCRL Blitz scale |
| Lucas Chess STS, hash 128, depth 5 | **1736** (Coach 1.0: 1585) |

Notes:

- The head-to-head figure is against Coach's own predecessor, which overstates
  the gain against other engines. The gauntlet (about +205 over Coach 1.0.1's
  CCRL Blitz 1597) is the better guide to real-world strength. It was run on an
  earlier 2.0 build, before the later evaluation steps.
- The gauntlet estimate is not an official CCRL rating: book and hardware
  differ from CCRL conditions.
- Lucas STS at fixed depth mostly measures evaluation, not search or time use.

## What changed

Speed (identical play, faster):

- Faster quiescence check scan, repetition scan, Zobrist/TT layout, attack
  tables and SEE: about 1.8x nodes per second over 1.0.1.

Search:

- Late move reductions, adaptive null move, principal variation search at the
  root, history gravity and malus, razoring, SEE pruning in the main search,
  singular extensions, mate-aware root tie verification, a depth-0 fallback
  move, and safer handling of unfinished iterations on timeout.

Evaluation (Texel-tuned):

- Tapered piece-square tables; bishop pair, mobility, rooks on the 7th and
  behind passers; endgame draw scaling; pawn threats and outposts; endgame
  passed-pawn strength; two-minors-for-rook and minor-for-pawns corrections;
  trapped-rook penalty; castling-history fix; the hand-set king-safety term was
  removed after it measured as a loss. The passed-pawn stopper penalty is capped at
  the passer's own worth (final step, +20.9 +/- 14.3 Elo).

Time management:

- Soft time limit, best-move stability, and a plateau rule whose clock gate now
  scales with the time control (`PlateauGateMode=Fixed` restores the old 90 s
  gate). At 2 minutes + 1 second this halved near-instant moves.
- Opening variety option for unbooked play.

Correctness:

- Quiescence stalemate detection, colour-symmetric evaluation fixes (also
  present in 1.0.1), PV legality guard, no-legal-move search guard.

Every switchable change keeps an environment or UCI option that restores the
1.0.1 behaviour; see `js/docs/CHANGELOG.md` for the step-by-step list with
each step's measured Elo.

## Files

- `Coach-2.0.0.exe` (self-contained Windows x64 UCI engine)
- `Coach-2.0.0-node.zip` (optional compact Node.js distribution; Node.js 18+)
