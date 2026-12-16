# Conservative Tactical Source Masks

Date: 2026-12-15. Status: completed, promising opt-in candidate; not promoted.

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

## Implemented Gate Context

The original batch generator body is preserved behind an absent-source-feature
gate and remains available to tests. The independent raw full-legal filter
oracle additionally checks that every tactical source appears in the mask.
Tests cover2560 legal walk positions, all fixtures plus EP/pin/promotion/
castling/check/promoted-material cases and the quiet-start empty-mask path.

Existing q legal-existence and full in-check generation remain untouched.
The source route records each actual legal-generator API call, not one call
for an empty wrapper. Counters validate the exact per-fixture identity:
control gen_calls - candidate gen_calls = candidate q_source_empty.
Callback batches/inventory may decrease, tactical appends and all other
non-target work must match. Source masks/attack calls/candidate bits/empty
exits are exported explicitly, and generation_ns includes source-scan cost.

The full992 comparison/strict/profile/frozen evaluator/quiescence/layout/
compatibility/default/A/A gate remains. Cache is OFF in both timed primary
roles, though combined-feature compatibility tests still exercise it. No
match, default, clock, evaluation or version change.

## Completed Result

Source `29ce0297a7016b3366e5dcb956cc400beb59721e`; [run 49736326909](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49736326909).
688 engine test executions, all992 exact comparisons, strict/accounting/
profile/compatibility and frozen evaluator/quiescence/layout gates passed.
Direct masks/tactical sequence oracles cover2560 legal walk positions plus
all special cases. No failed preliminary run or match.

At depth5, base/history legal-generator calls fell5.728%/3.692%, callback move
inventory51.883%/45.580%, and tactical-filter callback batches81.896%/78.692%.
Empty-source skips190136/57978 exactly equal per-fixture legal API call savings.
Extra cost is explicit:921170/359137 mask scans and10872839/4172873 attack
API calls. Tactical appends, nodes, scores, roots, PVs, evaluation requests/
computations and all non-target counters matched. Not fewer legal choices.

| Comparison | Median Reference/Candidate | Faster Repeats | Non-Short Cases |
|---|---:|---:|---|
| Same-source base | 1.041547 | 6/6 | 11/11 faster |
| Same-source history | 1.029924 | 6/6 | 9/9 faster |
| Pinned previous base | 1.035209 | 6/6 | 11/11 faster |
| Pinned previous history | 1.025861 | 6/6 | 9/9 faster |

Same-source corpus time reductions about3.99%/2.91%, descriptive only.
Kiwipete shares48.95%/54.25%; disabled ordinary/history medians1.010047/
0.999349 and A/A0.999485/0.993219 retain host/build uncertainty. Never
multiply these ratios by the earlier batch result from a different host.
[Complete evidence](evidence/q-source-mask-20261215.json) retains all contexts,
positions and extra operation costs.

Keep source masks opt-in and static-eval-cache OFF in the preferred research
stack. No default/version/release/main change or hardware/strength acceptance.
Next a report-only cloud pass over existing artifacts: recover detailed cache
costs and mine root-depth stability/clean losses before changing search policy.
