# Tactical Batch Filtering Plan

Date: 2026-12-15. Status: preregistered next implementation, no results.

The TT diagnostic found only 0.627% of history/probe generation calls occur at
existing TT cutoffs. Keep TT keys/history safety unchanged and instead test a
remaining hot-path redundancy: generate_q_tactical expands every legal move
before testing is_tactical, including the quiet moves it discards.

## Narrow Opt-In Treatment

Add q-batch-filter, depending on q-legal-probe and disabled by default.
Outside check, filter each cozy-chess legal PieceMoves destination bitboard
before iterating it. Keep non-pawn captures; for non-promoting pawns keep
off-file destinations (including legal en-passant); retain every promotion
destination and all underpromotion choices. Never add destinations and never
alter the legal-existence probe or the full in-check generation path.

Use the existing pinned MIT library's public batch/from/to/file/rank API;
new Coach code is independent, with no external engine implementation copied.
The library may emit multiple batches with the same from square; do not
assume uniqueness. Filtering must preserve the exact original subset order.

## Gates Before Timing

- Direct raw-sequence oracle: full legal batch expansion followed by the
  existing is_tactical predicate, not another masked implementation.
- Thousands of deterministic legal positions, both sides, promoted material,
  legal/pinned EP, quiet/capture promotions and check evasions.
- Existing independent full-mode quiescence oracle, max-ply/draw/mate ordering,
  interruption/history balance, root-filter, warm-TT and lifecycle gates.
- Separate counters for original per-move filtering checks and callback batches;
  report eliminated checks honestly, not fewer generated legal moves. All
  other counters, nodes, scores, roots and legal PVs must match.
- Same-source controls with filter/tables/probe and candidate plus only this
  feature, both with/without PVS/history/reserve.
- Pinned prior tested source controls and ordinary disabled-default/A/A checks;
  preserve the literal frozen ordinary production body/profile-layout guard.
- Full strict/release/profile/compatibility gates and 992 exact comparisons
  before serial uninstrumented alternating-order hosted diagnostics.
- No matches, seed changes, time changes, default promotion or version bump.
  Shared-runner timing remains descriptive; a neutral/negative result is kept.
