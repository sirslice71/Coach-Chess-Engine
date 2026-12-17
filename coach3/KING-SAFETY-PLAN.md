# King Safety Plan (Coach 3.0, hand-written evaluation)

Status: plan only. Order: after the time-management pack and non-pawn correction history.
Recorded 2026-12-17 from a plan the user shared (drafted by another AI assistant), checked against what the Coach 2 evaluation already has. The parity path (`coach2-eval` and `--parity` builds) stays frozen; this goes behind its own feature in the match build.

## What Coach 2 already has (checked in the source, 2026-12-17)

- `coach2_eval/terms.rs` `shield`: only when castled; for each of the three shelter files, -3 if the pawn has moved one square, -6 if it is missing. Middlegame only (tapered to 0 in the endgame).
- King piece-square tables (middlegame and endgame) and castling urgency in the opening terms.
- `KingTerms.castled` and `KingTerms.safety` exist but are always 0 in the released evaluation.
- Rook open and half-open file bonuses (8 and 4) and king-rook coordination, but nothing for open files *near a king*.
- No king zone, no attacker count, no safe checks, no pawn storm, no pawn holes.
- Search: check extensions exist (capped, with a larger root check extension), and search nodes score threefold, fifty moves and dead material as draws. Quiescence does not stand pat when in check; it searches the evasions (checked in `quiescence_node`).

So the biggest gap is dynamic king danger: several enemy pieces bearing on a weakened king. That matches the two example positions the user's plan cited (move 20 with Black's queen, rook and bishops aimed at White's stripped kingside, and move 42 where `Rxg6+` opens Black's king).

## Design (from the user's plan)

1. King zone: the king's square, its 8 neighbours, plus one more rank toward the enemy.
2. Accumulate a danger score for each king:
   - attacker count and weights by piece (knight 2, bishop 2, rook 3, queen 5), counted only with at least two attackers, or the queen plus one;
   - attacked zone squares, more for squares defended only by the king;
   - safe checks by piece type (squares that give check, are not attacked by us, and are not occupied by the attacker's own pieces);
   - shelter and storm by rank on the king file and its neighbours;
   - open and half-open files next to the king;
   - pawn holes in the zone that no friendly pawn can cover any more;
   - fewer danger points for defenders in the zone; large cut when the attacker has no queen.
3. Turn danger into centipawns quadratically (about `d * d / 4096`, depending on scale), cap it (500 to 800 cp), and taper it out with the existing phase.
4. Compute with bitboards from cozy-chess, and skip early when there are fewer than two attackers or no enemy queen, to keep speed.

## Tuning and testing

- Texel tuning on 0.5 to 2 million quiet positions with game results, validation split by game (not by position), monotonic limits (queen > rook >= minor > 0; missing shelter worse than intact), about 15 to 25 grouped parameters. Include sharp middlegames, not mostly drawn endgames.
- Watch double counting with the existing shield and king tables: soften those if the new terms cover the same thing.
- Matches: same pack format as before (10+0.1, 1,500 games, paired openings, OpeningVariety=false), new term on vs off, everything else identical. Verdict rule unchanged.

**Claude notes:**
- Before tuning, measure first: add the danger term with hand values, run the pack, and only then tune. Tuning data needs a licence check like the NNUE data.
- Speed matters at 10+0.1: record nodes per second with and without the term in the ledger.
- Starting values in the user's plan are suggestions, not measured. The two example positions become regression tests (score direction and the best move at a fixed depth), not tuning targets.
