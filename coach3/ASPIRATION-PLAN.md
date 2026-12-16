# Root Aspiration Trial

Date: 2026-12-15. Status: preregistered next implementation, no result.

## Evidence and Fixed Treatment

The report-only mining pass found about96% of non-mate consecutive root-score
transitions at current depth>=5 stayed strictly inside25cp, in both roles.
That is correlated descriptive evidence, not a speed guarantee.

Add aspiration, disabled by default. At depths1..4 use the original full
window. Starting depth5, if the previous completed score is non-mate, try
[previousScore-25,previousScore+25]. A score at/outside either edge is a bound:
perform exactly one full[-INF,INF] root re-search. Do not tune widths, start
depth or retry schedules until a favorable result appears. Mate-class previous
scores always use the full window. Constants are selected prospectively from
our own predeclared bands, not copied engine implementations.

This is an intentional alpha-beta tree change, not selective pruning.
Completed depth and raw minimax score must match control; equal optimal roots
may differ. Nodes/PVs need not match when active, but every PV must be legal
and every candidate root independently forced through the pinned reference.

## Safety Boundary

- Preserve the entire original disabled search_selected body literally, with
  a source guard against tested29ce0297a7016b3366e5dcb956cc400beb59721e.
  Keep frozen895 quiescence/static_eval/SearchProfile guards too.
- New compile-time mode code only for opt-in/tests; independently test full
  mode and aspiration mode. Defaults/version/clocks/TT keys/eval unchanged.
- Never publish a failed-window score/PV as a completed iteration. Re-search
  preserves valid TT/history state but not a failed PV as a completed result.
- Node/time/stop budgets accumulate over both attempts. Interrupted attempts
  keep the last exact completed iteration/legal fallback; unwind history.
- Test forced fail-low/high, exact boundary scores, full-key draw rights,
  mate distance/sign, root filters/empty roots, warm TT and retry interruption.
- Retain all10 clean mined positions with full history as independent regression
  gates, not tuning targets. Cache/check-eval/heaps remain OFF in primary roles.
- Separate profile-only attempt/success/fail/re-search/interruption/publication
  counters. Record extra work; do not call lower node counts Elo.

## Cloud Gate Plan

Use filter/tables/probe/batch/source controls with PVS+reserve, once without
quiet history and once with it. Same-source and pinned29ce controls.
Keep the current992 transparent no-aspiration exact checks, full strict/release/
profile/compatibility/default/A/A gates. No intentional policy may weaken those.

Add324 exact lab checks:160 pinned-v-current controls at depths3..6;80
aspiration-inactive standard cases at3/4;64 inactive legal-walk cases at4;
20 inactive mined cases at4. Add184 active policy cases with independently
reference-forced candidate roots:80 standard at5/6,64 walks at5,40 mined
at5/6. Total1500 lab comparisons including the unchanged992, not1500 unique
positions or a statistical sample. Legal-walk seed20261215 stays fixed.

Check raw scores separately on standard depth5/6 to avoid UCI mate-rounding
masking a ply-distance error; profile/plain parity remains exact within each
aspiration build. Do not require active-policy node/PV equality with control.

Prepare policy binaries/tests/lint first. Then run the full transparent pipeline
and finally policy verification/measurements with no further builds. All
serial uninstrumented alternating-order timings occur after the last build.
Use one standard hosted job with the existing60-minute bound, seven-day
report-only artifacts, no paid/larger runner or tournaments.

Report six policy timing contexts: same-source and pinned candidate pairs,
plus pinned-v-current disabled-control preservation, for both policy stacks.
Depth6, one warmup then six measured serial repeats, with per-position/short-
case/time-share summaries. Keep all results; shared-host timing is descriptive,
not hardware/strength acceptance. No match, seed reroll, default/version/main/
release/local change or copying GPL/AGPL engine code.
