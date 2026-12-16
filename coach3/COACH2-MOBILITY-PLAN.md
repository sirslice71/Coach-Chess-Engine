# Coach2 Mobility Port Plan

Reference: released v2.0.0 / efc9907e55ab2f4550b71d1cc767c6eb3c0932dd.
After verified UCI safety checkpoint3528392, continue the isolated coach2-eval feature. No playing-search dispatch/default/evaluation-weight promotion.

## Exact Semantics

Released evaluateMinorPieceMobility calls countKnightMobility, countBishopMobility and countSlidingMobility. Knights and bishops count geometric pseudo-legal empty/enemy destinations (include first enemy blocker, exclude own blocker, do not go through either). Knights and bishops DO NOT exclude enemy-pawn attacks. Rooks and queens use the same geometric occupancy rule but additionally exclude destinations attacked by an enemy pawn using Attack.pawn, which has an adjacent-file guard. This is not the separate passed-pawn helper's edge-wrap defect.
All four default weights are4. Output each signed White-minus-Black component and total. No taper, side-to-move adjustment, check/pin legality exclusion or castling/EP destination. A pinned piece may still contribute geometric mobility. Slider squares excluded for pawn safety do not stop a ray; only actual occupancy stops it.

## Representation

Use Cozy's verified attack bitboards with current occupancy,remove friendly occupancy,then enemy-pawn attack mask ONLY for rook/queen. These are attack sets,not generate_moves,which would incorrectly remove pinned/in-check destinations or enemy-king attacks. Preserve literal default weights and provenance. Do not silently promote safer mobility to minors as a correctness fix.

## Independent Gates

1. New pure research module and dedicated --mobility probe;keep existing --components16-field interface and foundation/scaling gates unchanged.
2. Exact five-field comparison against all210 current independently validated/recreated default rows (56original+154external);retain all existing reference coverage/count checks. Explicitly reject mixed source/env roles and malformed probe columns.
3. Independent scalar coordinate/ray oracle in Rust tests,not Cozy attack calls;check fixture corpus,legal deterministic walks,pins,own/enemy blockers,pawn exclusions and a/h edges. Use legal FENs accepted by the locked library;do not reintroduce the raw illegal9pawn Kiwipete.
4. Distinct-value/mutated-field tests for every Python component mapping;source attribution to released score.mobility fields and their sum. Add prospective pinned/static fixtures where legal move generation would differ.
5. Full strict/default/feature/frozen1072 gates and retained210x16/210scales/1921rounding gates. No strength/speed/match acceptance from static parity.

No implementation or new parity result is established by this plan. Keep Muse447-row corpus/shadows separate until independent integration passes. Continue remaining opening/rook/outpost/pawn/tactical terms after this component,then accepted search/clock work and independent paired Coach2 comparison.
