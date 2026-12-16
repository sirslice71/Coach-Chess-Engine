# TT Denominator Diagnostic

Date: 2026-12-15. Status: completed; all accounting/exact gates passed.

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

## Result

Source `f71c4814d80fe2c5588460549966311a7112bf29`; [run 49720303573](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49720303573).
591 engine test executions, 15 independent-validator tests, 24 reporting
sentinels and all **1152** exact/profile comparisons passed. Frozen ordinary
body/profile layout, strict gates and all TT partition equalities passed.
No match ran.

At depth6, history/probe has 419803 actual TT probes, 89733 hits (21.375%),
35616 cutoffs (8.484% of probes), 52215 too-shallow hits (58.189% of hits),
and 5859 collisions (1.396% of probes). Those cutoffs follow only **0.627%**
of all generation calls; without Kiwipete, 0.788%. Base-probe values are
0.186% / 0.225%. These are operation-count fractions, not CPU-time limits.

The data does not identify a broken TT or justify board-only score reuse.
Most matching misses are shallow entries from earlier work, not invalid
bound comparisons. Moving generation at existing TT cutoffs is a smaller
target than previously unmeasured intuition suggested. Deprioritize it for
now without deleting history safety.

[Complete derived JSON](evidence/tt-diagnostics-20261215.json) preserves
whole/without-Kiwipete totals, all eight timing contexts and preliminary
failures. Ordinary default median0.988887 versus its A/A0.992366 shows
remaining shared-host/build uncertainty; no zero-regression or speed-acceptance
claim. Instrumented elapsed values are never speed evidence.

Initial failures were formatting, then a test that wrongly required stores
even in a warmed all-cutoff search. The corrected test requires cold stores
and checks reset/probe/partition identities on both searches; no counters,
engine decisions or thresholds were waived.

Next narrow hypothesis: mask legal move-generator batch destinations before
expanding them into individual tactical moves. Preserve exact promotion/EP/
capture order and all check evasions; this is not capture pruning. Continue
with opt-in sentinels and independent controls, not another smoke rerun.
