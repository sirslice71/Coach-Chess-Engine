# Changelog

All notable changes to Coach will be documented here.

---

# v2.0.0 - Strength Release
Released: December 2026

Measured vs Coach 1.0.1 at 2 minutes + 1 second (1,500 games, build before
the final stopperfix step): 1313 wins, 60 losses, 127 draws, 91.8%,
+418.8 +/- 26.3 Elo. See
`docs/release-notes-v2.0.0.md` for the gauntlet and Lucas STS results.

Each playing change below passed its own fastchess SPRT against the previous
accepted build (10+0.1 unless noted; kept on an early H1 verdict or above 50% at the
1,500-game cap).
Elo is that step's own measurement; the steps were measured one after another,
so their sum (+498 +/- 89) is a rough total, not a head-to-head result.

| Step | Change | Elo |
| --- | --- | ---: |
| speed | Q1/Q2, Zobrist/TT layout, attack tables, SEE (1.8x nps, identical play) | +165.1 +/- 29.9 |
| stalemate2 | Quiescence stalemate guard | +2.4 +/- 18.3 |
| q4v2 | Timeout: adopt a move from the unfinished iteration only if exact or a proven fail-high | +13.8 +/- 26.5 |
| lmr | Late move reductions, log formula | +15.2 +/- 26.6 |
| q5 | Soft time limit: no new iteration after 55% of the budget | +34.4 +/- 17.4 |
| nullmove | Adaptive null move | +3.7 +/- 16.9 |
| plateau | Time-aware root plateau rule (accepted on longer PC controls) | -8.0 +/- 25.1 |
| rootpvs | PVS at the root | +13.7 +/- 15.5 |
| matetie | Mate-aware root tie verification | +10.0 +/- 12.6 |
| q6 | History gravity and malus | +6.2 +/- 15.1 |
| evalblock | Tapered PSTs, bishop pair, mobility, rook terms, Texel tune | +87.1 +/- 22.0 |
| razoring | Razoring | +5.1 +/- 14.2 |
| seeprune | SEE pruning in the main search | +10.4 +/- 15.2 |
| razorloose | Razoring margins 400/300 | +8.3 +/- 13.6 |
| stability | Best-move-stability time management | +8.6 +/- 14.1 |
| egscale | Endgame draw scaling | +14.8 +/- 13.4 |
| threats | Pawn threats and outposts (Texel retune) | +5.1 +/- 15.8 |
| fallback | Depth-0 fallback move (5+0.05) | +8.8 +/- 13.2 |
| ksafety0 | Hand-set king-safety term removed | +45.2 +/- 16.1 |
| passer | Endgame passed-pawn strength | +10.4 +/- 14.4 |
| singular | Singular extensions | +3.5 +/- 14.0 |
| minorimb | Two-minors-for-rook / minor-for-pawns corrections | +0.9 +/- 14.0 |
| trappedrook | Rook boxed in on its king's wing | +7.0 +/- 14.5 |
| castlefix | Castling-history penalty for a displaced castled king | +5.3 +/- 14.9 |
| stopperfix | Passed-pawn stopper penalty capped at the passer's own worth | +20.9 +/- 14.3 |

Also in this release:

- Scaled plateau time gate is the default (2:00+1 PC test vs the fixed 90 s
  gate: 500 games, 56.4%, +44.7 +/- 23.1 Elo, instant moves 26% -> 12.6%).
  `PlateauGateMode=Fixed` restores the old gate.
- Opening variety option, PV legality guard, no-legal-move search guard,
  colour-symmetry evaluation fixes, invariant tests (eval symmetry,
  incremental hash/eval, independent movegen check).
- UCI identity `Coach 2.0.0`.

---

# v1.0.1 - Arena Shutdown Fix
Released: November 2026

## Fixed

- Coach now closes its input stream when a GUI sends `quit`, allowing the
  process to exit even when Arena keeps the parent stdin pipe open.
- Both the self-contained Windows executable and compact Node.js package now
  pass repeated Arena-style launch, search, and shutdown checks.

## Unchanged

- Search, evaluation, time management, and playing strength are unchanged from
  Coach 1.0.0.

---

# v1.0.0 - Public Engine Release
Released: October 2026

## Added

- Self-contained Windows x64 UCI executable build.
- Default 256 MB UCI hash configuration.
- MIT license and public-source release metadata.

## Changed

- Public engine identity is now `Coach 1.0.0`.
- Release documentation now distinguishes historical position-test estimates
  from a future CCRL-calibrated rating.

---

# v0.3.0 - Foundation
Released: June 2026

## Added

- Board representation
- Piece lists
- Material tracking
- Legal move generation
- Attack detection
- Check detection
- Castling
- En passant
- Promotion
- Undo
- FEN import/export
- Perft testing
- Evaluation framework
- Logger
- Developer panel

## Changed

- Evaluation redesigned around chess principles instead of piece-specific bonuses.

## Fixed

- Capture highlighting
- Castling rights restoration
- Piece list synchronization
- Undo consistency
- FEN loading

## Maintenance Releases
Coach v0.3.1 – Stability
June 2026

Fixed
✅ Material evaluation no longer changes when pieces move.
✅ addPiece() is now used strictly for board state updates.
✅ Material changes occur only during setup, captures, promotions, and FEN loading.

Coach v0.4.2
June 2026

✓ Negamax search complete
✓ Alpha-Beta pruning
✓ Checkmate detection
✓ Stalemate detection
✓ Search statistics
✓ Cutoff counter

Coach v0.4.4-alpha
June 26, 2026

Engine Core
✅ Board representation
✅ FEN loading
✅ Make/Undo
✅ Legal move generation
✅ Check detection
✅ Evaluation
✅ Negamax
✅ Alpha-Beta pruning
✅ Basic move ordering
✅ Search statistics
Gameplay
✅ CPU can make a move
✅ CPU can play both White and Black
✅ CPU vs CPU works from the console



# Coach Chess Engine

## v1.1 (In Progress)
June 27, 2026

### Added

- GameState manager

### Planned

- Threefold repetition
- Fifty-move rule
- Insufficient material
- Game over dialog
- Engine information panel
- Principal variation

========================
Coach v0.3.0

June 28, 2026

Board v2 - Incremental piece list updates

- Removed updatePieceLists() from makeMove()
- Preserved Perft correctness
- Preserved Search Integrity
- ~20x faster search in tested positions
