# TT-First Ordering Opportunity Diagnostic

Date: 2026-12-16. Status: prospective profile-only audit; no sorting change.

The full/deferred heap did not show speed gains, while eager scalar keys did.
Before another selector implementation, measure a narrower possible saving:
if a legal highest-priority TT move already cuts off as the first searched
move, the sorted tail was unused. A future TT-first stage could defer tail
keying/sorting, but its extraction/branch cost may offset the saving.

## Exact Diagnostic

Add separate profile-only ordering-opportunity counters, not frozen
SearchProfile fields. No timing thresholds, TT/window/ordering/eval/clock or
production branch changes. Fields absent from ordinary Searcher layout.

Count nontrivial eager main sorts/moves; TT move matching sorted first and
allowed at root; actual first-move TT beta cutoffs; conservative unused tail
keys len-1 at such cutoffs. Split root and null-window eligibility/cutoffs.
Exclude terminal/TT-score-returned/len0..1/lazy ordering from this supported
eager diagnostic. Do not treat a null-window bound as a full exact root score.
Counter eligibility is recorded only after existing eager sorting; cutoff
count only after existing child completion/alpha>=beta, no behavior changes.

Use normal public search reset/lifecycle. Show per-fixture partitions, baseline
main-v-q key denominators and aggregates with/without Kiwipete. Tail keys are
only work opportunities, not fewer CPU instructions or an estimated speedup.

Primary uninstrumented/profile variants are the full preferred packed stack,
with andwithout PVS/history/reserve; all optional pawn/short-scratch/compactTT/
aspiration/cache/check-eval/heaps OFF. Fixed depths4 and6. Compare160 exact
plain/profile fingerprints, plus all1072 existing normalized strict/counter/
frozen/default/A/A gates. Pinned control213f190ba0ef8938b82f94a7faee25777479529b,
not oldNode baselines. No new engine feature or match.

Pre-implementation matrix clarification:160 means20 cases x2 depths x4 roles:
wide control/history primary roles plus the already-built compact candidate/
history parity roles as secondary consistency checks. The>=10% decision uses
only primary wide history, never the compact parity roles. No extra builds
after timed gates; later repeated gate timings do not replace the original
compact-TT decision evidence.

## Prospective Decision Rule

Only implement a TT-first deferred-tail trial if conservative saved tail keys
are>=10% of actual total ordering keys in the history depth6 corpus both with
andwithout Kiwipete, and at least6 non-short standard fixtures show nonzero
opportunities. Otherwise record and choose a different bottleneck.
This is a prioritization gate, not hardware/strength acceptance or a target
to tune. Root/policy/TT state and original eager total order must still match
exactly if a later implementation proceeds. Never alter rules after seeing
the report to force a trial.

One standard hosted60min job, serial builds/gates and diagnostics,7day report-
only artifacts, no executables/local/main/release/default/version changes or
paid runners. No repeated host/seed/benchmark until a favorable result.
