# Conservative Tactical Source Masks

Date: 2026-12-15. Status: preregistered next implementation, no results.

The exact-identity evaluation cache is correct but did not improve most
non-short cases. Keep it OFF. Use filter/tables/probe/batch as the control
stack, with/without PVS/history/reserve, plus only q-source-mask as treatment.

## Narrow Hypothesis

generate_q_tactical_batched still invokes the full legal generator and only
then discards quiet destinations. Precompute a conservative from-square mask
of pieces that can pseudo-geometrically capture enemy occupancy, plus every
penultimate-rank pawn and conservatively all pawns on any EP flag. Use the
pinned MIT cozy-chess attack APIs for pawn/knight/king/bishop/rook/queen geometry,
then its existing generate_moves_for(fromMask) for actual legality and the
existing destination-batch tactical filter.

Masks may overinclude pins/illegal captures but must never omit a legal
tactical source. No pseudo move is accepted as legal. Empty source masks can
skip the second legal-generator invocation, never the legal-existence probe.
Keep full in-check quiet evasions and all promotion/underpromotion/EP cases.
This is redundant generation removal, not capture pruning or a new chess engine.

Attack scans/masks can cost more than generation saved. No improvement is
assumed from source appearance or counters.

## Predeclared Gates

- Add q-source-mask depending on q-batch-filter, disabled by default.
- Original batched generator remains the disabled source shape/test oracle.
- For thousands of deterministic legal positions, compare the exact raw full-
  legal-then-is_tactical sequence; independently assert every legal tactical
  origin belongs to the conservative mask. Include both sides, promotions,
  EP pins, double/check cases, castling and promoted material.
- Existing full-mode q oracle, terminal/draw/max-ply ordering, root filters,
  interruption/history balance, warm TT and UCI lifecycle gates remain.
- Honest counters: actual legal-generator API calls/callback inventory/batches
  may fall; source scans/attack API calls/candidate bits/empty exits are new
  costs, explicitly reported. generation_ns includes source-mask work.
- Buffered tactical moves, requests/evaluation computations, ordering, TT
  decisions, exact nodes/scores/roots/PVs and other counters must match.
- Full strict/release/profile/compatibility gates and992 exact comparisons.
  Pinned reference9953db87d9d3dffba8733e5d1a3df09922aac02e with cache OFF;
  frozen895 default evaluator/quiescence/layout guard separately.
- Same-source and pinned comparisons, disabled-default preservation and A/A
  normalized-path alternating serial diagnostics, only after all builds.
  Per-position/short-case/Kiwipete limits retained. No instrumented speed claim.
- No match, seed reroll, capture/evaluation/time changes or default promotion.
  Preserve a neutral/negative result; do not refine the mask until timing wins.
