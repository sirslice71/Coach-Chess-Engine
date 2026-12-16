# TT Denominator Diagnostic

Date: 2026-12-15. Status: preregistered implementation, cloud validation pending.

## Why This Next

The independent-opening probe smoke passed 561 engine tests/992 exact
comparisons and all 3444 legal moves, scoring 14-11-7 (54.6875%). That small
result does not justify promotion or another identical match. The remaining
static audit question is whether conservative TT reuse is actually a useful
next speed target. A hit rate divided by all nodes is misleading because
quiescence does not probe the TT.

## No Search Policy Change

Keep the context-qualified score key, rule-50/repetition handling, bounds,
replacement behavior, legal ordering, clocks, default features and version
unchanged. Add a separate TtProfile field only in profile builds; do not alter
the frozen ordinary SearchProfile layout. The instrumentation records decisions
but never controls search. Ordinary builds have no counter field or updates.

Every probe belongs to exactly one class: empty slot, nonempty key collision,
root hit ignored for score, matching entry too shallow, exact/lower/upper
cutoff, or matching usable-depth bound that cannot cut. Matching classes must
sum to the existing tt_hits counter; cutoff classes to tt_cutoffs.

At actual store time re-read the slot after descendants have searched: classify
empty, same key or collision replacement. The old probe-time entry may no
longer describe the overwritten slot. This is observation only, not a change
to replacement policy.

## Fixed Evidence Policy

- Keep the full 992-comparison, strict/release/profile/source-boundary pipeline.
- Require TT partition equality between corresponding transparent controls.
- Reuse verified uninstrumented/profile binaries in four contexts: filter/table
  control and probe candidate, each with/without PVS/history/reserve.
- Cold Hash32MB searches at depths4 and6 on all20 existing fixtures. Match every
  profile row's depth/nodes/score/bestmove/legal PV against its plain counterpart:
  160 additional comparisons. No new seed, evaluation tuning or matches.
- Validate every row's partitions, legacy counters and true-probe denominators.
  Print both whole-corpus and without-Kiwipete totals and keep per-position TSVs.
- Treat all instrumented elapsed times as unusable for speed acceptance.
- Report percentage of generation calls occurring at TT cutoffs as a possible
  upper-bound opportunity, not permission to move terminal/draw tests or proof
  of saved CPU time.
- No board-only score reuse, TT-key simplification or history removal.

Synthetic tests exercise class partitions, mate normalization, replacement
classes, reset behavior, exporter widths and invalid report inputs. The
ordinary-production body/profile-layout guard remains mandatory.

The existing hosted job remains bounded and serial, with seven-day report-only
artifacts. The completed smoke is no longer automatically repeated: its
workflow step needs an explicit [coach3-smoke] commit-message marker and still
uses its frozen policy. This diagnostic commit does not contain that marker.

## Decision Rule

If TT cutoffs are a tiny fraction of generation work, prioritize another
measured bottleneck rather than assume TT changes will help. If promising,
design a separate narrow opt-in experiment with terminal/draw/history tests
and exact fingerprints before any timing claim. Preserve the outcome even if
it closes off this idea. No default promotion is authorized by this diagnostic.
