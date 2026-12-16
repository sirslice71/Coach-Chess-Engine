# Tactical Batch Filtering Plan

Date: 2026-12-15. Status: completed, promising opt-in candidate; not promoted.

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

## Implemented Gate Context

The previous tested source is f71c4814d80fe2c5588460549966311a7112bf29.
Keep a separate frozen895 checkout for the literal ordinary-body/layout guard,
and use the tested previous checkout for probe-control/default preservation.
Normalized path staging, pinned ordinary controls, A/A rebuilds and 992 exact
comparisons remain. The only allowed counter reduction is q_filter_checks;
callback batches, generated-move inventory, buffer appends and every other
non-timing counter must match. No second legal-generation pass is introduced.

The direct batch tests cover 2560 deterministic walk positions plus fixtures
and special moves, reusing empty search contexts rather than allocating a
transposition table for every sample. All four promotion choices are retained.
The unbatched implementation remains available as a test oracle and is not
compiled into production when the batch feature is enabled.

The completed TT diagnostic is now also explicit-marker-only, not repeated
on every subsequent edit. Neither diagnostic nor match marker is present in
this implementation commit. Existing full accounting tests remain mandatory.

## Completed Result

Source `b9530692e2a1e1cd9b7b91f5e92ac43192c43bca`; [run 49724625793](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49724625793).
620 engine test executions, all 992 exact comparisons, strict format/lint,
profile/compatibility/accounting and literal frozen-source guards passed.
Direct batch tests cover 2560 seeded positions plus special cases.

At depth5, per-move generator filtering checks fell from28069254 to0 base
and11481766 to0 history. Callback batches, legal-generator inventory, appends,
TT decisions, evaluation requests and all non-target counters matched.
This is less predicate work, not fewer legal moves or a different tree.

| Comparison | Median Reference/Candidate | Faster Repeats | Non-Short Positions |
|---|---:|---:|---|
| Same-source base | 1.071670 | 6/6 | 11/11 faster |
| Same-source history | 1.055492 | 6/6 | 9/9 faster |
| Pinned previous base | 1.073272 | 6/6 | 11/11 faster |
| Pinned previous history | 1.051879 | 6/6 | 9/9 faster |
| Disabled ordinary | 1.001301 | 3/6 | Mixed |
| Disabled history | 1.004205 | 5/6 | Mixed |
| A/A ordinary | 1.000695 | 3/6 | Mixed |
| A/A history | 1.002339 | 5/6 | Mixed |

Same-source corpus median time reductions about6.69% /5.26%, descriptive only.
Kiwipete still contributes49.38% /54.87%; short cases and hosted scheduling
remain limits. Legacy JSON labels ending -probe mean the pinned probe-enabled
control versus batch candidate in this run, not a new legal-probe treatment.
The feature-context/source metadata is authoritative.

[Complete derived evidence](evidence/q-batch-filter-20261215.json) preserves
all contexts and per-position/repeat values. No failed preliminary game runs,
no new match, no seed selection or default promotion. Next isolate a bounded
exact-identity static-evaluation cache, keeping this stack opt-in.
