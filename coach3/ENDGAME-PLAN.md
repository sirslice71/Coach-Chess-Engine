# Endgame Plan (Coach 3.0, hand-written evaluation)

Status: plan only. Order: after king safety.
Recorded 2026-12-17 from a plan the user shared (drafted by another AI assistant), checked against what the Coach 2 evaluation already has. The parity path stays frozen; changes go behind their own feature in the match build.

## What Coach 2 already has (checked in `coach2_eval`, 2026-12-17)

Much of the suggested list is already there, with small weights:
- Passed pawns: rank tables (middlegame up to 40, endgame up to 140), connected (+12) and protected (+10) passers, own king support (+18), blocked (-10, or -18 by the king), extra endgame push per rank, distant enemy king bonus, a lone-runner term, promotion-square control and contest, and stopper/blockade quality.
- Rook behind a passed pawn (+7, plus 7 more in the endgame) and rook on the seventh (+16).
- Endgame scale out of 64 (`terms.rs` `endgame_scale_counted`): two knights alone is 0; no pawns and less than a rook ahead is 8; wrong-colour rook pawn with the defending king near the corner is 0; opposite-coloured bishops is 32 (bishops only) or 48 (with other pieces); otherwise 64.
- Mop-up for driving a bare king to the edge, and endgame king piece-square tables.

Not found: an explicit rule-of-the-square race against the enemy king, a scale for rook versus minor piece, scale cases for pawn-down rook endings, or tablebases.

## Candidate changes (from the user's plan, adjusted)

1. Passed-pawn race: when the defender has only a king (or cannot reach), test whether the king is inside the pawn's square; large endgame bonus for an unstoppable runner.
2. More scale cases: rook versus minor piece with few pawns; one-pawn endings where the defending king stands in front; opposite-coloured bishops with locked pawns (lower than 48).
3. Retune existing passed-pawn and king-activity weights rather than adding new overlapping ones.
4. Syzygy tablebases (3 to 5 pieces, about 1 GB): WDL in search above a small depth, DTZ at the root, no castling rights. Needs a Rust prober; `shakmaty-syzygy` is the usual pure-Rust one, but it uses the `shakmaty` board, so we would need a conversion from cozy-chess and a check of its licence and any unsafe code in it. Tablebase files stay on the user's PC and are not stored in the repository.

**Claude notes:**
- The user's plan misread parts of its three example positions (for example it gives the side with the rook a bishop pair), so those positions become regression tests to study, not evidence for a particular term.
- The plan's notes on square colours contradict each other; Coach 2's existing `square_color` helper and its wrong-rook-pawn test are the reference.
- Endgames are a small share of 10+0.1 games, so expect small gains and long tests; use the same 1,500-game pack first and a longer run only on a near-pass.
- Watch the fifty-move counter and stalemate in any new scale case.
