# Muse Reference Lab Checkpoint 1

Received/read 2026-12-16. Archive SHA256: 21512691ac10bf25e1092bcb28648d6c7191861500da4d016dab2326f8df159a.
Base: v2.0.0 / efc9907e55ab2f4550b71d1cc767c6eb3c0932dd. Eval-only evidence; no strength claims.
[File hashes and integrity checks](evidence/muse-reference-lab1-20261216.json).

## What Was Checked Here

Read-only inspection of the supplied archive, reports, three small shadow patches and structured exports; no extraction, patch application, engine/generator/Stockfish execution or local build.
Parsed 447 released and 447 all3 rows, matching IDs/final FENs/history lists and source commit. Verified supplied evaluate/fresh-FEN checks, group sums, raw/scaled totals and scaling deltas are internally consistent. The released histories contain 8983 moves, not independently replayed here.
Released export: 93/447 nonzero colour-flip totals; shadow all3: 0/447. all3 changes 61 rows, mean absolute delta 69.7377cp among changed rows, maximum 257cp. Dual exports: passed_rank 48 changed rows (max257cp), edge_wrap 6 (max40cp), signed_round 8 (exactly1cp). These are checks of submitted data, not independent evaluation or legality verification.
Muse separately reports 6479/26106 (24.8%) asymmetric random-game positions and 0/29106 asymmetric all3 sweep positions. The broad sweep files are not included in this archive; do not conflate those figures with the 447-row corpus or claim our rerun.

## Port And Candidate Policy

Faithful compatibility uses released_v2.0.0.jsonl, not shadow_all3. Preserve explicit JavaScript signed-round semantics in the released-compatible treatment. Keep passed_rank, edge_wrap, signed_round and all3 as separate corrected candidates with provenance. Their correctness rationale is not a playing-strength acceptance gate; all3 changes evaluations by up to257cp and needs independent tactical/match validation before default consideration.
The two large supplied patch bundles contain executable lab tools and are not blindly applied. Before using all447 cases as an integration oracle, transfer inert data, verify every history/final independently, regenerate from the pinned released source, compare term mappings and full values, and keep shadow output separate. Current cloud reference coverage remains the previously recorded independently regenerated56+167 rows until that work passes.

## Rollback Semantics

- COACH_STOPPER_CAP=0 restores the uncapped stopper penalty: the rollback.
- COACH_STOPPER_CAP_FRACTION=0 removes the stopper penalty; NOT a rollback.
- Negative, invalid and empty fraction values use the released default1, according to source and Muse's report.
- Castle-history rollback and both legacy castling penalty values at -60 reportedly match row-for-row.
- Cache-off invariance is a representation correctness check, not a strength change.

Muse reports each rollback affecting only its own term/totals, fresh-process validation across447 rows. Our older13-row rollback gate is narrower; do not claim it establishes this expanded result.

## Slow Sentinels

Read supplied56-position Stockfish classification: 3 unchanged,37 score-text drift,4 moved to mined target,11 alternative moves within the stated30cp comparator,1 depth18 flag cleared under deeper mate analysis. Muse reports zero newly identified regressions and32 still-open mined targets, including21 still choosing the old mined move. These are relative-to-historical-snapshot diagnostics, not proof that every current move is sound.
Do not refresh snapshots, waive failures, or label the release suite entirely green from this report. Preserve existing gates, label historical expectations explicitly when independently justified, and carry the open positions into a separate diagnostic set. Restricted Stockfish searches at differing depths and the30cp policy are evidence with limitations, not exact minimax oracles.
Muse's Linux suite reports448 pass/4fail/70skip/1todo out of523. The reported platform/resource explanations remain external classifications, distinct from the prior successful hosted Windows release result.
