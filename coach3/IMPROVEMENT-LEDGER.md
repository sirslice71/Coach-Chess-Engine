# Coach 3.0 Cloud Improvement Ledger

## Program

Ongoing cloud-only improvement under the active Codex goal. Work is confined to
`coach3/` and branch-scoped workflows on `codex/coach-3.0`. Do not use the local
computer, Coach 2.0/Muse, main, releases, versions or paid/larger runners.
One bounded hosted workflow runs at a time. All defaults remain unchanged.
Finding a candidate or finishing an experiment is a checkpoint, not completion
of this ongoing program.

Use a narrow hypothesis, add sentinels, run strict correctness/compatibility
gates, measure deterministic work and descriptive repeated timings, then record
the outcome and choose the next evidence-backed experiment. Never choose
openings/seeds/results merely to obtain a passing score. Local hardware-sensitive
acceptance is deferred rather than bypassing the cloud-only boundary.

## Existing Evidence

- Published foundation: `579616f1f6462f2e9e6fba4b140752474ca586d3`.
- History candidate: 23-17-10 (56%), 1 s/move, 50 games but only eight starting
  FENs recycled. Encouraging smoke, not independent strength proof. See
  [quiet-history notes](QUIET-HISTORY-EXPERIMENT.md).
- Immediate heap code: `8955614f62dc195717c0a65777f275bfa1a17e56`.
  Correctness passed (75-test suites, compatibility, 160 exact comparisons);
  base timing ratio 0.9725 and PVS/history ratio 0.9994 on a shared VM.
  No demonstrated gain; disabled. See [heap notes](LAZY-ORDERING.md).
- Original-movetime forfeit cause remains unresolved despite a subsequent clean
  reserve-enabled 50-game run. Do not claim a hard real-time guarantee.

## 2026-12-15 - Deferred Repair

- Classification: correctness and work-reduction verified; no usable speed acceptance.
- Rationale: the immediate heap prepares the next root even when the current
  selected move ends the node. The preceding profile counted 490321 and 455197
  unselected tail moves in the base/history corpora; these are opportunity
  indicators, not counts of repairs necessarily eliminated.
- Change: opt-in `lazy-deferred-repair`; delay repair until another request.
  Do not change key snapshots, ordering, evaluation, pruning or clocks.
- Required evidence: [deferred-repair gates](DEFERRED-REPAIR.md), including 320
  exact comparisons, all feature suites and no increased per-fixture heap work.
- Result: code `c21d345d9bdf14c7e444eefe6c82d4b7cd16812f`; cloud run
  [49630808574](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49630808574)
  passed 638 test executions and 320 exact comparisons. Heap comparisons fell
  8.57% base / 9.40% PVS-history, with no per-fixture increase.
- Timings: improves the immediate heap (ratios 1.0151 / 1.0421) but not the
  usable eager baseline (0.9738 base, 1.0060 PVS-history). Shared-VM diagnostics
  only; six measured repeats, many sub-10 ms cases.
- Decision: disabled, no promotion or strength match. No local work was used.
- Next decision: prioritize the unmeasured quiescence sorting filter before
  another heap variation. Do not repeat an unchanged heap experiment or infer
  Elo from timings.

## Validation Backlog

Replace the recycled eight-opening policy with a reproducibly selected,
deduplicated set of genuinely different starts and an untouched holdout before
strength acceptance. Keep paired colors, binary hashes, fixed settings, legal
PGN/protocol validation and remaining-clock evidence separate from fixed-time
search quality. No tournaments are queued solely to fill the backlog.

## Next Experiment - Quiescence Throughput Isolation

Status: passed; promising opt-in candidate, not promoted.

The existing `q-tactical-ordering` flag filters only quiet moves that non-check
quiescence already ignores, after legal terminal/draw tests and before sorting.
The old combined throughput profile saved 86.4% of ordering keys and 11.7% of
evaluation calls at depth 3, with identical nodes. That combined evidence is
not a standalone speed result for this flag. The unchanged predicate, legal
check evasions, promotions, en passant and quiet-only non-stalemate positions
already have sentinels.

Next gate: isolate this flag against same-source and pinned controls, both with
and without PVS/history, retain independent exact fingerprints and history
state, check deterministic ordering-work changes, and collect longer serial
diagnostic repeats after compilation. Keep eval tables, unused-check-eval
skipping, heaps and new pruning out of this first comparison. No match until
the candidate earns promising prior evidence.

### Validation Prepared

- Reuse the shared transparent-optimization harness with explicit experiment
  and measurement-depth parameters; retain the archived modes.
- Candidate `q-tactical-ordering` alone, with/without PVS/history/reserve.
- Keep engine source and defaults unchanged. Exclude both heaps, table eval and
  unused-check-eval skipping from the primary timing/counter comparisons.
- Require 240 exact comparisons at depths 3/4/5, full relevant release tests,
  strict Clippy, non-targeted counter equality and per-fixture key non-increase.
- Fix diagnostic depth at 5 before collecting six alternating measured repeats.
  Report short cases and do not compare ratios across different hosted runs
  as if they were controlled measurements.
- See [isolated filter protocol](QUIESCENCE-FILTER-CLOUD.md). Decide from actual
  standalone evidence, not the old combined operation-count result.

### Executed Result

- Protocol/source `b68c19394c46d692a494555f19feb6e2b326be0b`; [run 49635407465](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49635407465) passed.
- 484 test executions, strict lint/format, 240 exact comparisons at depths 3/4/5;
  profiles and all non-targeted counters preserved.
- Depth-5 ordering keys: 82.57% fewer base, 76.92% fewer PVS/history/reserve;
  no per-fixture increase.
- Shared-VM median ratios 1.418880 base / 1.399212 history, faster 6/6 each.
  Many short positions; corpus-weighted descriptive timing, not hardware/Elo proof.
- Retain as promising opt-in candidate. Do not promote defaults or run a match
  solely to convert a timing ratio into a strength claim.
- Full numbers and expiring artifact identity: [filter result](QUIESCENCE-FILTER-CLOUD.md).
- Next work: independent validation breadth and separate evaluation-throughput
  isolation, not another unchanged heap experiment. Cloud-only boundaries hold.

## Next Gate - Quiescence Independent Position Breadth

Prepared after the successful isolated-filter result; no outcome claimed yet.
Add a fixed seed (`20261215`) 32-position legal-walk corpus and 256 external
exact comparisons at depths 4/5 across pinned and same-source base/history
controls. Preserve all existing 240 comparisons, counter gates and diagnostic
protocol. Publish full replayable commands/FENs with reports. Random walks are
coverage only, not a realistic opening/strength holdout or an Elo sample.
No engine/default changes; no local work or match. See [breadth protocol](QUIESCENCE-BREADTH.md).

### Broader Gate Result

- Source `1044b499cce4186b506ef4454755b8205710183d`; [run 49640551696](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49640551696) passed 512 test executions,
  all strict lint/format/profile gates and 496 exact comparisons, including
  256 seeded-walk comparisons. Initial helper-lifetime/format failures were
  fixed explicitly; no tests, seeds or comparisons were waived.
- Same deterministic ordering-key savings as the first isolated run.
  New shared-runner corpus ratios 1.523561 base / 1.443531 history, faster6/6
  each, remain descriptive and are not pooled with the earlier run.
- Walks establish equivalence coverage, not realistic opening or strength evidence.
- Keep filter opt-in. Next: standalone eval-table arithmetic throughput,
  with per-position diagnostics and the broader preservation gates retained.
- Full outcome/provenance: [breadth result](QUIESCENCE-BREADTH.md).

## Next Experiment - Isolated Evaluation Tables

Status: prepared; execution/result pending. Test existing `eval-tables`
alone, with/without PVS/history/reserve, deliberately excluding the filter,
check-eval skipping and heaps. Require all 496 fixed/walk comparisons, full
release/lint/compatibility gates and every non-timing operation counter equal.
Add per-position fixed-corpus timing medians, short-case counts and reference
time shares so a few dominant fixtures cannot masquerade as broad coverage.
No engine source/default change or match. See [table protocol](EVAL-TABLE-CLOUD.md).

### Table Run Reporting Failure

Run [49644615760](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49644615760)
passed 496 exact comparisons and all engine/counter gates but stopped in the
new per-position diagnostic summary guard. No timing acceptance/result claimed.
Repair numeric aggregation/indexed argument binding, add a cheap helper-only
cloud preflight, and rerun unchanged engine gates. See the table protocol.

### Isolated Table Result

- Source `fa5eb2a76846d5bf0b095c09fc914cf6e52cd09d`; [run 49647946874](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49647946874)
  passed 512 engine tests, seven reporting sentinels, 496 exact comparisons,
  strict lint/format and all profile counters/fingerprints.
- Reporter repair verified: ordered-dictionary field measurement yielded null;
  explicit numeric projection yielded the correct 120 in preflight. No
  incomplete-run timing was used.
- Hosted corpus median ratios 1.073204 base / 1.095924 history; faster6/6 each.
  All 11 base/nine history cases without short samples favored the candidate.
  Kiwipete contributes 49.05% / 56.27% of reference time. Diagnostic, not Elo.
- Promising opt-in candidate. Next incremental combination check: tables over
  the quiescence-filter control, measured on the same host. Do not multiply
  separate hosted ratios or promote defaults automatically.
- [Full result](EVAL-TABLE-CLOUD.md), [durable JSON](evidence/eval-tables-20261215.json).

## Next Gate - Incremental Tables over Quiescence Filter

Prepared: same-host comparison of `q-tactical-ordering` controls against that
context plus `eval-tables`, both with/without PVS/history/reserve. Preserve
all 496 comparisons, full suites/lint/profile gates and per-position diagnostics.
Explicit control-feature manifests and tested feature construction prevent
accidental bundling. No default, engine-code, clock, version or local change.
Do not multiply ratios from preceding hosted runs. See [incremental protocol](Q-TABLES-INCREMENTAL.md).

### Incremental Table Result

- Source `be25c3f52ef2bd166760e640ada18bc71e0e49d2`; [run 49651422136](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49651422136)
  passed 512 engine tests, ten preflight cases, 496 exact comparisons and
  all strict lint/format/profile gates.
- Incremental table-over-filter hosted median ratios: 1.164616 base /
  1.127553 history, faster6/6 each. All non-short positions favored tables;
  no slower per-position medians. Corpus domination/short-case limits remain.
- Promising opt-in combination, not promoted and not an Elo result. Preserve
  same-host paired evidence; do not multiply ratios across hosted runs.
- [Full result](Q-TABLES-INCREMENTAL.md), [durable JSON](evidence/q-tables-incremental-20261215.json).
- Next: isolate existing `q-check-eval` over the filter+table control while
  preserving maximum-ply evaluation, draw/mate priority and full check evasions.

## Next Experiment - Unused In-Check Evaluation

Prepared: isolate existing `q-check-eval` over the verified filter/table
control, both with/without PVS/history/reserve. Keep maximum-ply evaluation
and every quiet evasion; all 496 comparisons, full gates and per-position
hosted diagnostics remain. Only evaluation-call counts may fall, with no
per-fixture increase. Compiler elimination can make this neutral; call counts
alone do not justify promotion. No Rust/default/clock/version/local change.
See [unused-check-evaluation protocol](Q-CHECK-EVAL-CLOUD.md).

### Unused Check-Evaluation Result

- Source `8bb23a4cf8f538b246ad221ecb5bf63d5bf359d3`; [run 49656200539](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49656200539)
  passed 512 engine tests, 12 preflight cases, 496 exact comparisons and all
  strict lint/format/profile gates.
- Evaluation calls fell 9.9222% base / 9.0748% history; other counters and
  fingerprints matched, including maximum-ply/static and quiet-evasion gates.
- Hosted median ratios only 1.014822 / 1.023162, faster6/6 each; much smaller
  than removed call counts. Correct secondary opt-in candidate, not promotion.
- [Full result](Q-CHECK-EVAL-CLOUD.md), [durable JSON](evidence/q-check-eval-20261215.json).

## Next Implementation - Deferred Quiescence Buffers

Investigate `q-legal-probe`: early legal-existence probe outside check, then
buffer only the existing tactical subset when needed. Preserve full quiet
check evasions, terminal/draw ordering and ply-cap behavior. This is not new
pruning and may be slower because it adds generation work. Implement with
independent same-source mode oracles, honest generator/buffer counters and
744 predeclared default/incremental exact comparisons before timing.
No implementation/result is claimed yet. [Detailed plan](Q-LEGAL-PROBE-PLAN.md).

### Legal-Probe Implementation Prepared

Opt-in `q-legal-probe`, one shared compile-time mode implementation, safe
MoveList buffer helpers and four direct mode/generator/history/ply-cap tests.
New append/probe counters distinguish less buffering from extra generator
work. Keep 744 exact ordinary-default and incremental preservation comparisons.
Also measure pinned controls versus candidate and disabled defaults versus
pinned defaults, preventing a refactor-induced slower control from creating
a false gain. Six diagnostic pairs; all source/default invariants remain.
Cloud validation pending; no correctness/performance result or promotion yet.

### Legal-Probe First Result and Disabled-Default Concern

- Source `361b4b81e61c1ee315570069e959079e9f2df158`; [run 49680165652](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49680165652)
  passed 540 tests, 14 preflight cases, 744 exact comparisons and all counters.
- Buffer appends fell 91.79% / 91.13%; generator calls increased as reported.
  Pinned-control timing ratios 1.258144 / 1.304449, faster6/6 each, promising.
- Disabled defaults nevertheless had ratios 0.964915 / 0.967899, faster0/6.
  Do not accept or hide that consistent shared-host regression.
- Next narrow hypothesis: remove Option buffer representation, keep the plain
  false-mode shape and rerun every unchanged gate/diagnostic context. Cause
  remains unproven; no default promotion or match.
- [Detailed result/plan](Q-LEGAL-PROBE-PLAN.md), [durable first-run JSON](evidence/q-legal-probe-first-20261215.json).

### Plain-Buffer Follow-Up and Profiling Storage Hypothesis

Run [49684005948](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49684005948),
source `214523a97ca770618a92ef2cde840b5327cf330b`, passed all 540 tests/744 comparisons and unchanged
inventories. Pinned candidate ratios 1.043203 / 1.085731, but disabled defaults
still 0.982357 / 0.985165. Different hosted run: do not infer a controlled
representation speed delta. Feature remains disabled/unaccepted.
Next isolate the two counters into profile-only storage, restoring the original
SearchProfile layout for ordinary builds. Keep every gate and timing context.
[Derived follow-up evidence](evidence/q-legal-probe-plain-20261215.json).

### Profiling-Storage Isolation Outcome

Source `422e88b94ebd0529e95f22e56008c4a59b46c1c8`; [run 49688181243](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49688181243)
passed 540 engine tests, 14 preflight cases, 744 exact comparisons and all
strict/counter gates. Pinned-base probe timing is essentially flat/mixed
(1.006413; 8 faster versus 12 slower position medians), while the pinned
history context remains promising (1.082593; faster6/6 rounds). Disabled
default medians are near 0.995 with ranges crossing one, not proof of zero
regression. Do not infer causality by comparing different hosted runs.
Keep probe disabled/unaccepted; filter+tables remain the better-supported
generic candidate. Next evidence: preregistered same-host form ablation with
history and disabled-default controls, not an unchanged rerun or a match.
[Full analysis](Q-LEGAL-PROBE-PLAN.md), [durable JSON](evidence/q-legal-probe-profile-isolation-20261215.json).
Automatic goal still usage-limited; this explicit manual continuation only
records the completed run. No new workflow or default promotion.

## Next Experiment - Same-Host Normalized-Path Ablation

The goal service now reports active again; the agent did not reset its budget.
Preregister one dataset comparing five frozen source forms, with identical
manifest/source paths and A/A rebuild controls. Fifteen uninstrumented builds,
1612 exact comparisons, 22 paired timing diagnostics after all builds finish.
Keep current strict/release/compatibility gates and prove current engine source
unchanged from the prior tested snapshot. No new engine code, default changes,
local work or matches. Do not repeat until a lucky host appears; inconclusive
results keep probe disabled. [Full protocol](Q-SAME-HOST-ABLATION.md).

### Normalized-Path Ablation Outcome

[Run 49697289645](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49697289645),
protocol `e6c15dc4a644383c4f3a62918e796940e0f04960`: 288 fresh tests, 15 fixed-path builds and all
1612 exact comparisons passed. A/A medians near one; pre-probe source near
reference. All three disabled probe forms remained slower in every round
(ordinary ratios about0.971-0.974, history0.964-0.977), while direct form changes
were small/mixed. All probe-history forms beat pinned reference around1.30,
but that does not clear the disabled-default regression. Keep unaccepted.
Next: restore the frozen ordinary production quiescence entry point and gate
experimental code at compile time; retain shared test oracles and normalized
controls with A/A rebuild checks. No more unchanged form/host reruns.
[Full result](Q-SAME-HOST-ABLATION.md), [derived JSON](evidence/q-normalized-ablation-20261215.json).

## Next Change - Frozen Ordinary Production Boundary

Restore the entire ordinary quiescence body from the pinned reference behind
an absent-feature gate. Compile probe/generic helpers only for opt-in/tests;
add a production-entry/full-oracle dispatcher sentinel and literal source guard.
Keep original profile layout, weights, clocks, defaults and versions.
Normalize measurement build paths with verified source copies and package-only
cleanup; add ordinary A/A rebuilds. Require 992 exact comparisons, all prior
counter/strict/release gates and eight diagnostic pairs before any conclusion.
No promotion or match. [Full protocol](Q-PRODUCTION-BOUNDARY.md).

### Frozen Production Boundary Result

Source `c8a9ae2771c95870a14cef698fabb95fef687dc5`; [run 49701846148](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49701846148)
passed 547 tests, 992 exact comparisons, all strict/counter gates and the literal
1943-byte default-body/profile-layout guard. History probe ratios 1.083557
same-source / 1.101588 pinned are promising; base same-source is near flat.
Disabled defaults are near0.998 with mixed positions, versus rebuild controls
near1.002-1.003. No large slowdown repeated, but this is not proof of zero
regression or hardware acceptance. Keep feature opt-in. Next: one bounded
paired-opening cloud smoke with genuinely different starts and independent
legal/protocol/clock validation, not a new timing-only rerun or promotion.
[Full result](Q-PRODUCTION-BOUNDARY.md), [derived JSON](evidence/q-production-boundary-20261215.json).

## Next Evidence - Bounded Independent-Opening Cloud Smoke

Preregister 32 games on 16 new legal/deduplicated starts, paired colors, seed
20261215, fixed200ms, 32MB/1 thread/concurrency1, ponderoff, max100 fullmoves.
Compare the verified history filter/table control against only the probe added.
Pin/hash-check official CuteChess and pin external chess1.11.2 validation;
require legal PGN/protocol/clock agreement. Manager tolerance20ms, never raised
after failures. One bounded standard job (60min for verification+finite match),
7day report-only artifacts. No games run yet and no defaults promoted.
[Full preregistered policy/tool pins/openings](CLOUD-SMOKE-PLAN.md).


### Independent-Opening Smoke Result

Source `eab389dd47082dbcc8c6b434115ae3adaf23a4ec`; [run 49710474278](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49710474278):
561 engine tests, 15 validator tests, 992 exact comparisons and all strict/
profile/frozen-source gates passed. Candidate **14-11-7, 54.6875%**; 16
distinct color pairs, four better/three worse/nine tied. All 3444 moves/PVs/
positions legally verified, no protocol/clock failures; maxima176/177ms.
Median completed depth7 each. One length draw, white score70.3%; smoke only.

History probe remains promising opt-in, not accepted/default-promoted. Small
base gains and disabled-default/A/A uncertainty are retained in the complete
[derived evidence](evidence/q-probe-smoke-20261215.json). No Elo inference,
pooled host ratios or favorable-opening retry. Two pre-game harness failures
(formatting and caught-native-exit leakage) are documented, not discarded.

Next: read the previously unmeasured TT denominators/rejection classes at
deeper fixed depth before changing score keys or history safety. This is a
profile-only diagnostic, not a board-only score-reuse patch or another match.


## Next Diagnostic - TT Probe Denominators

Add profile-only probe/rejection/bound/store partitions without changing TT
keys, history safety, replacement or production decisions. Require the full
992 comparison gate and 160 extra depth4/6 plain/profile fingerprints in four
contexts. Report actual-probe rates and whole/without-Kiwipete aggregates;
instrumented timings cannot justify a speed claim. Keep the frozen default
layout/body guard. No new matches; completed smoke requires an explicit
message marker to run again, not every subsequent source commit.
[Preregistered diagnostic and decision policy](TT-DIAGNOSTICS.md).


### TT Denominator Result

Source `f71c4814d80fe2c5588460549966311a7112bf29`; [run 49720303573](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49720303573):
591 tests, 24 report sentinels and 1152 exact/profile comparisons passed.
At depth6 history/probe, TT cutoff8.484% per actual probe but only0.627% of
generation calls (0.788% without Kiwipete); most hits shallow, collisions1.40%.
Not a CPU-time bound or a broken-TT diagnosis. Deprioritize generation-at-TT-
cutoff work, keep context-qualified score keys. Preserve full uncertainty and
preliminary test failures in [evidence](evidence/tt-diagnostics-20261215.json).

Next: independent opt-in tactical batch masks to avoid expanding discarded
quiet moves; preserve every existing legal/tactical choice and check evasion.
Require direct sequence oracles, honest check/batch counters and all992 exact/
strict/profile/pinned/disabled-default/A/A gates. No match or promotion.
[Preregistered batch plan](Q-BATCH-FILTER.md).


### Batch-Filter Implementation Prepared

Opt-in q-batch-filter depends on q-legal-probe and uses public MIT-library
batch destination masks. Direct raw-sequence comparisons cover2560 legal
walk positions, fixtures, both EP sides/pins, quiet/capture underpromotions,
castling and check cases. Honest per-move predicate/batch counters distinguish
less predicate work from unchanged generated-move inventory/buffer appends.

Require the full992 exact/strict/profile/source-boundary pipeline against
the previous tested control source, plus pinned disabled-default/A/A
diagnostics. All non-target counters must match. Original generation stays
the test oracle; no in-check route, source version or default changes.
Cloud validation pending; no speed/strength result or new match claimed.


### Tactical Batch Result

Source `b9530692e2a1e1cd9b7b91f5e92ac43192c43bca`; [run 49724625793](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49724625793):
620 tests, all992 exact comparisons and all strict/profile/frozen/accounting
gates passed. Generator per-move predicates28069254/11481766 ->0; all other
work/fingerprints unchanged. Same-source median ratios1.071670/1.055492,
faster6/6 rounds and all11/9 non-short fixtures. Disabled defaults nearA/A
variation; retain uncertainty and Kiwipete domination, not hardware/Elo acceptance.
Promising opt-in candidate, no match or default promotion.
[Full result](Q-BATCH-FILTER.md), [JSON](evidence/q-batch-filter-20261215.json).

Next isolate a fixed8192-entry static-eval cache with exact piece/color/turn
identity verification, not hash-only score reuse. Preserve the original
disabled static_eval body, TT/draw safety and all992 exact/pinned/default/A/A
gates. No result assumed, resizing, match or promotion.
[Preregistered cache plan](STATIC-EVAL-CACHE.md).


### Exact-Identity Evaluation Cache Prepared

New static-eval-cache opt-in, fixed8192 entries/additional<=1MiB and exact
piece/color/turn identity verification after hash tags. Forced full-key/
index/zero collisions,2560-board direct HCE oracle, clear/warm/cold/accounting
sentinels; no search-bound/draw/weight/clock change or extra dependency.

Keep original disabled static_eval body literally guarded, all default
features empty, separate profile-only cache counters and the full992 exact/
strict/pinned/normalized/default/A/A pipeline. Record memory and actual
computations separately from evaluation requests. Validation pending; no
speed/strength result, resize, match, promotion or release claimed.


### Evaluation Cache Outcome

Source `9953db87d9d3dffba8733e5d1a3df09922aac02e`; [run 49730284642](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49730284642):
661 tests and all992 exact/strict/profile/frozen/partition gates passed.
Fresh HCE computations down31.96%/34.01%, requests/nodes/roots/scores/PVs unchanged.
But same-source hosted medians only1.009000/1.005421, and6/11 base plus7/9
history non-short fixtures slower; Kiwipete favors cache and dominates totals.
Correct but not a supported broad speed candidate. Keep it disabled/out of
preferred stack; no resize/reroll, match or promotion.
[Full analysis](STATIC-EVAL-CACHE.md), [JSON](evidence/static-eval-cache-20261215.json).

Next conservative tactical source masks over the cache-OFF batch stack:
use public attack geometry only to overinclude potential tactical origins,
then proven legal generate_moves_for and existing destination filtering.
Count extra scans/attacks honestly, keep legal-existence/check routes intact,
and require all992 exact/default/pinned/A/A gates before any timing claim.
[Preregistered source-mask plan](Q-SOURCE-MASK.md).


### Tactical Source Masks Prepared

Opt-in q-source-mask implies batch/probe, conservatively selects pseudo
tactical origins then uses pinned cozy legal generate_moves_for and destination
masks. Legal-existence/check-evasion routes remain unchanged. Raw sequence and
source-superset oracles cover2560 legal boards and special cases; original
batch generator retained for disabled/tests.

Expose actual legal API/callback savings alongside added masks/attack scans/
source bits/empty exits. Validate per-fixture gen-call savings exactly equal
empty-source exits; all buffered tactics and other search/eval/TT work remain
identical. Full992 strict/profile/frozen/pinned/default/A/A gates pending,
with evaluation cache OFF. No speed/strength result or match claimed.


### Source-Mask Outcome

Source `29ce0297a7016b3366e5dcb956cc400beb59721e`; [run 49736326909](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49736326909):
688 tests, all992 exact/strict/profile/frozen/accounting gates passed. Legal
API calls down5.73%/3.69%, callbacks down51.88%/45.58%, with extra10.87m/
4.17m attack calls explicitly counted. Same-source ratios1.041547/1.029924,
faster6/6 rounds and all11/9 non-short fixtures, with pinned results favorable.
Promising opt-in, not hardware/Elo/default acceptance. Keep cache OFF.
[Full result](Q-SOURCE-MASK.md), [JSON](evidence/q-source-mask-20261215.json).

Next switch evidence sources: a small cloud report-only pass to recover actual
cache allocation/profile detail and mine old smoke root-depth stability plus
clean-loss positions. Fixed25/50cp bands and selection rules are preregistered.
No builds/searches/matches or engine edits in that pass; any analysis-only
workflow marker must enforce an unchanged-source guard.
[Mining protocol](ARTIFACT-MINING.md).


### Report-Only Mining Prepared

New guarded analysis marker selects one15-minute read-only Actions job, not
an engine build. Exact tested-source ancestry plus --no-renames/NUL diff
rejects source/Cargo/tests/runtime/unrelated changes. Only new analyzer/tests,
workflow and Coach3 docs/derived evidence may differ; normal source commits
still use full verification.

Read two pinned report artifacts, independently revalidate all smoke moves/
clocks, recover actual cache bytes/all-row profiles, and summarize fixed25/50cp
root-depth transitions/clean losses with full history. No tuning, engine launch,
new match, local work or default change. Mining results pending.


### Report Mining Outcome

Analysis `f52fc5c89470628492da6866b091a46d8e7806a8`; [run 49742422312](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49742422312):
unchanged engine29ce verified,15+12 Python tests and all3444 saved moves
revalidated; zero engine builds/searches/games. Cache actual640KiB/80-byte
entries, assessment unchanged. Candidate late-root4437 CP transitions,
4.079% escape25cp,3.358% escape50cp; mate cases separated, no gaps/bounds.
26 eligible drops yielded10 unique loss-game positions with full histories.
No oracle-error, tie or strength claim.
[Full report](ARTIFACT-MINING.md), [JSON](evidence/artifact-mining-20261215.json).

Next separate opt-in aspiration trial: startdepth5,half-width25cp, exactlyone
full-window retry on fail; mate-center full-window, last-exact-only publication
and accumulated interruption budgets. Preserve literal disabled root body and
all992 transparent checks, add324 exact+184 policy lab cases with independently
forced roots/raw mate checks. Cache stays OFF. No match or promotion.
[Preregistered aspiration protocol](ASPIRATION-PLAN.md).

### Aspiration Outcome

Source `dab9b6f222a89602cce581e7c371ceebad909625`; [run 49755628536](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49755628536)
passed1206 tests, all1500 lab checks,80 raw-score/80 profile parity checks,
strict/compatibility/source guards. Same-source/pinned PVS ratios1.006490/
0.997586 vs disabled-control1.013259; history1.011557/1.010446 vs1.000378.
Mixed fixtures, no retries in standard-corpus windows. Correct opt-in but not
a supported broad speed step; no match, width/host/seed tuning or promotion.
Reporter-only failed run and setup failures retained in
[full evidence](evidence/aspiration-20261216.json), [result](ASPIRATION-RESULT.md).

Next compact u64 eager-sort keys that losslessly include moves and preserve
the exact existing primary/history/from/to/promotion total order. Keep original
disabled bodies and reference precedence, all992 transparent/counter/frozen/
normalized/default/A/A gates; aspiration/cache/heaps/check-eval OFF in primary
roles. Do not infer speed from byte counts. [Preregistered plan](PACKED-ORDERING-PLAN.md).

### Packed Ordering Outcome

Source `500c60871c3f1d763d17d3f5b2e07ca9cfc1eebc`; [run 49766323831](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49766323831)
passed790 tests,992 prior+80 mined exact checks, all counters/strict/compatibility/
literal boundary gates. Scalar scratch2048bytes vs tuple3072/4096.
Same-source ratios1.171898/1.211204, pinned1.187219/1.202121, faster6/6 rounds
and all11/9 non-short fixtures. Keep disabled/default/A/A uncertainty and
Kiwipete domination. Promising opt-in, not hardware/Elo/default acceptance.
[Full result](PACKED-ORDERING-RESULT.md), [JSON](evidence/packed-ordering-20261216.json).

Next one32-game fixed200ms paired smoke of the same preferred history/source
stack, only packed-ordering differs. Reuse prior16 starts honestly as reused,
not held-out; seed20261215,20ms manager margin never raised,max100fullmoves,
concurrency1,pinned external tools and independent rules/protocol validation.
No default promotion or favorable reroll. [Match policy](PACKED-SMOKE-PLAN.md).

### Packed Fixed-Budget Smoke Outcome

Source `3ccb351991b07ccd541ae065619f070da81caf77`; [run 49771469756](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49771469756)
passed790 tests/1072 exact checks and all gates, then32-game smoke:
candidate11 wins,11 losses,10draws,50%; pairs4better/4worse/8ties.
All3889 played moves/PVs/positions revalidated,no clock/process/protocolfailures;
median completeddepth7 each,maxmanager177ms each. Five length-cap draws.
Keep opt-in throughput evidence, but no strength/default acceptance or score-
seeking rerun. [Full result](PACKED-SMOKE-RESULT.md), [JSON](evidence/packed-smoke-20261216.json).

Next zero-engine artifact analysis on this exact report: depth-tail/material/ply
and shared full-history root observations, plus fixed clean-loss mining.
Preserve draw/TT/scheduling/reused-opening limitations and guard protectedsource.
[Prospective policy](PACKED-ANALYSIS-PLAN.md).

### Packed Report-Only Recovery

Analysis `ad6ef8d2a582dcd79f96228b0261b629139aaed3`; [run 49778825528](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49778825528)
passed15+12+16 Python tests, guard/provenance and all1072 archived exact/PV/
history checks; zero builds/searches/games. Across306 shared full-history
roots,candidate+1ply65,same241,shallower0; depth>=8 rates44.80% vs36.66%.
Correlated/descriptive, TT/scheduling unmatched; neutral match score retained.
Saved10 new clean-loss targets, no oracle-error/near-tie claim.
[Full result](PACKED-ANALYSIS-RESULT.md), [JSON](evidence/packed-analysis-20261216.json).

Next exact fixed16-slot short packed scratch,256-slot fallback. Separate
profile accounting for logical initialized slots/moves/routes, not hardware
writes. Preserve all1072 exact/strict/frozen/counter/default/A/A gates, primary
packed control with aspiration/cache/check-eval/heaps OFF. No match/tuning/
default promotion. [Prospective plan](SMALL-SCRATCH-PLAN.md).

### Short Scratch Outcome

Source `4347da81958cfaab626491d8bd9559750e340fc1`; [run 49781263939](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49781263939)
passed806 tests/all1072 exact/strict/profile/frozen/counter gates. Logical
scratch slots fell83.39%/80.17%, but same-source ratios1.000357/0.991917;
6/11 base and8/9 history non-short fixtures slower. Not a speed candidate:
leave packed-small-scratch OFF, no threshold/host tuning or match.
[Full result](SMALL-SCRATCH-RESULT.md), [JSON](evidence/small-scratch-20261216.json).

Next exact batched geometric pawn-origin masks, replacing individual pawn
attack lookups while preserving exact source bits and legal sequences.
Count bulk maps/origin bits and saved actual attack calls honestly; full
packed scratch stays preferred. Require all1072 gates, no match/promotion.
[Prospective protocol and MIT API provenance](Q-PAWN-SOURCE-PLAN.md).

### Batched Pawn Source Outcome

Source `5a405a27aa99dfce8f8736f6163828abeed68f3a`; [run 49788292301](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49788292301)
passed837 tests/all1072 exact/strict/profile/frozen gates. Exact source masks/
legal order preserved, actual attack calls down48.62%/48.81%, explicit bulk/
origin work counted. Same-source1.008849/1.009220,pinned1.014476/1.009863,
mixed fixtures and host/control limits. Correct small secondary opt-in, not
primary/default/strength acceptance. No match or reroll.
[Full result](Q-PAWN-SOURCE-RESULT.md), [JSON](evidence/q-pawn-source-20261216.json).

Next compact TT storage investigation: checked signed16 scores only after
locked-library material limits/HCE/mate-range proof. Keep entry count/indices/
keys/bounds/replacement fixed, report real table bytes, retain all1072 gates.
Pawn batching and short scratch stay OFF in primary full-packed controls.
[Prospective proof/gate protocol](TT-COMPACT-PLAN.md).

### Compact TT Outcome

Source `213f190ba0ef8938b82f94a7faee25777479529b`; [run 49795223723](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49795223723)
passed881 tests/all1072 exact/strict/profile/frozen gates, locked material/HCE
range proof and6144096 score/ply roundtrips. Actual entry24->16 bytes at fixed
counts/indexing; Hash32 backing24->16MiB (33.33% less), counters unchanged.
Same-source1.006570/1.014466 vs pinned1.004699/0.984247, host/control drift;
memory option, not reliable speed/default acceptance. No match or reroll.
[Result](TT-COMPACT-RESULT.md), [JSON](evidence/tt-compact-20261216.json).

Next profile-only TT-first cutoff opportunity audit atdepth4/6, exact plain/
profile parity and all1072 prior gates. Predetermine>=10% total-key tail
opportunity in historydepth6 with/withoutKiwipete and>=6 non-short fixtures,
before any deferred-tail implementation. Full packed control, secondary flags
OFF. No sort/policy/clock/default change.
[Prospective audit](TT-FIRST-DIAGNOSTIC-PLAN.md).

### TT-First Ordering Audit Outcome

Source `620216d0b14b83e98c08e9fe742ebf6badc3bb13`; [run 49801476696](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49801476696)
passed895 tests,1072 prior+160 profile exact checks,64 new sentinels/all gates.
Historydepth6unusedTTtail keys7.761920%whole/8.196382%withoutKiwipete,below
fixed10%threshold;11non-shortfixtures had opportunities. Do not implement,
lower thresholds or reroll. History mutation also requires snapshot cost if
key generation is ever deferred. [Result](TT-FIRST-DIAGNOSTIC-RESULT.md),
[JSON](evidence/tt-first-diagnostic-20261216.json).

Next distinct report-only king-capture ordering audit on the fixed packed
match. Frozen nonTT king attacker penalty20000 ranks legal captures below
quiets; measure prevalence/select<=6 examples from different opening pairs,
not losses/scores. Require>=2pairs before a future ordering-only trial. No
engine changes/oracle-error claims yet. [Prospective policy](KING-CAPTURE-AUDIT-PLAN.md).

### Legal King Capture Audit Outcome

Analysis `8527e293becd1955543b89e52c3ed4a88abc0711`; [run 49807439905](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49807439905)
passed15+12+23 tests,protected-source guard,3889 legal saved moves/1072 exact
records; zero engines.104 roots had king captures,98 behind quiets in static
nonTT model,85 eligible roots/14 pairs yielded6 first-ply-selected examples
from6 pairs.48 king captures were played; no bad-move/strength claim.
[Result](KING-CAPTURE-AUDIT-RESULT.md),[JSON](evidence/king-capture-audit-20261216.json).

Next fixed ordering-only king attacker1000 (abovequeen900),not material/eval
value. Preserve disabled formula; require independent pinned equal-score/
optimal-root policy gates,all1072 original exact checks OFF,1536 total lab
checks plus raw/profile probes,secondary flags OFF. No outcome-based rank
tuning,match/default promotion or local work.
[Prospective protocol](KING-CAPTURE-ORDERING-PLAN.md).

### King Capture Ordering Outcome

Source `446cfecb039bf762b184cf2abf41701ced3a2576`;
[run49822931048](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49822931048)
passed1458 test executions,1536 lab checks,160 raw-score/120 profile checks.
Same-source ratios1.380781base/1.170917history;all6rounds/all11non-short fixtures
faster,pinned1.379285/1.163957,disabled1.000477/1.003381.
Intentional tree ordering,not NPS/Elo/default acceptance;king rank1000 only.
Setup/oracle/harness failures retained,not speed rerolls.
[Result](KING-CAPTURE-ORDERING-RESULT.md),[JSON](evidence/king-capture-ordering-20261216.json).

Next one32game paired smoke on primary history/full-packed stack,only kingflag
different. Same16oldstarts explicitly reused,not held-out evidence;fixedseed/
200ms/20msmargin,no reroll. Full gates and independent legal/clock validation.
[Preregistered smoke](KING-ORDERING-SMOKE-PLAN.md).

### King Ordering Smoke And Coach2 Baseline Direction

[Run49839144199](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49839144199)
completed successfully:king candidate12-15-5/45.3125%,32games/16paired reused
starts,3740legal protocolmoves/PVs,no detected clock/protocol failure.
Median completeddepth7both. Small/reused smoke,not strength acceptance or
proof of regression. Keep experimental;no identical reroll.
[Result](KING-ORDERING-SMOKE-RESULT.md).

User direction2026-12-16:Coach2.0.0 is now the functional/strength reference
for the Rust successor,pinned efc9907e55ab2f4550b71d1cc767c6eb3c0932dd/v2.0.0.
Prioritize reference coverage and tuned-evaluation parity,then accepted
search/clock behavior,not more bootstrap-only gains. Nothing is ported by
this documentation change;no Coach3-v-Coach2 result exists yet.
[Successor baseline and next gates](COACH2-SUCCESSOR-BASELINE.md).

### Continuous Successor Goal And Collaboration

2026-12-16: user requests the whole Coach2-to-Rust roadmap plus ongoing
improvement,not a goal that ends at parity or one candidate.
[Current working objective](CONTINUOUS-GOAL.md) records ordered checkpoints,
acceptance/loop/resource boundaries and continuous operation.
[Proposed Muse/Claude briefs](COLLABORATION-BRIEFS.md) separate frozen Coach2
semantics/reference data,independent adversarial review,and Codex integration.
No external assignment dispatched;app goal status is separate from repo docs.

### Coach2 Frozen Evaluation Reference Checkpoint

Source d9d440ce35efbdd4f9a30b27b16c78ec462238b4;
[run49857491100](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49857491100)
passed6 exporter+6 validator+29 unchanged released evaltests,
18474 incrementalpositions and40 independent legal/material/PST/phase rows.
One documented+1cp stopper colour-total asymmetry isolated to pawnShield.
Castling-history term is geometric/right-based,no hidden historical flag.
No Rust/default/search/strength change. [Protocol](COACH2-EVALUATION-REFERENCE.md),
[result](COACH2-REFERENCE-RESULT.md),[JSON](evidence/coach2-reference-20261216.json).

Next isolated Rust material/phase/tuned-PST foundation,then term-by-term
evaluation parity. Keep the continuous successor objective active.

### Rust Coach2 Evaluation Foundation

Source c7c16d69179e204ebbe2bbaecc41c09379f367bf;
[run49860986281](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49860986281)
passed1068 Rust test executions,all1072 original exact/frozen/default gates,
56x8 foundation fields,768 tablescalar values and1921 rounding cases.
New module defaultOFF,no playing/search/eval dispatch change.
[Result](COACH2-FOUNDATION-RESULT.md),[JSON](evidence/coach2-foundation-20261216.json).

### External Port Audit And Reference Pack Received

Claude22fixtures(including1negative illegalinput),Muse112default+13rollback
rows received. Read/hashed/inspected,NOT independently regenerated yet.
Released source confirms passed-index/edge-attack/signed-round hazards.
Use exact released compatibility oracle and separate corrected treatment;
do not equate parity with chess correctness. Opening variety OFF and real
search-info smoke required for future comparisons. No release/tag changes.
[Decisions and pending validations](PORT-AUDIT1-DECISIONS.md).

### External Port Audit Replay Verified

Source0b6ed36c3e82ca6abe3eaf99746ac8ac2f9f413a;
[run49868195533](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49868195533)
passed167 independent rows(154default/13rollback),all6 rollback switches in
fresh processes,47 Claude observations+6 Muse documented totals,original56
reference checks,and11Python+10Node tests. Illegal negative rejected before
Coach2.9/77 nonzero colour pairs include -71/+40/+67cp witnesses.
10 fields remain explicitly pending search/shadow checks;not full original
Muse112-row output-byte comparison. No Rust/default/search/release change.
[Result](PORT-AUDIT-REPLAY-RESULT.md),[JSON](evidence/port-audit-replay-20261216.json).

Next explicit Rust in-tree mate/full-history EP/draw/input oracle gates,
then remaining evaluation port. Existing pinned-EP key tests already passed,
so do not change correct Rust repetition behavior based on an unverified claim.

### King, Bishop, Scale Components And Audit Checkpoints

Source79bc5774a08eb006fd1faf5ab0aa2985e4caa4e7;run49871502902 passed1128 Rust test executions,1072 original exact checks,210x16 component fields/210 scales/1921JS-round cases,retained56x8/768PST/1921sym-round and strict/default/frozen gates. Six normative boundaries and exact audit pending allowlist verified. DefaultOFF,not complete HCE or strength acceptance. [Result](COACH2-COMPONENTS-RESULT.md).

Claude checkpoints2/3:source-confirmed rejected-position stale-search safety issue prioritized;raw high halfmove metadata must be preserved without changing draw strategy. Independent31674-position confirmation is Claude's run,not ours. Pinned-EP concern withdrawn. [Decisions](PORT-AUDIT23-DECISIONS.md).

Muse lab1 received:447released+447all3 rows,read-only data integrity/arithmetic checked;61changed byall3,max257cp,0/447 shadowflip totals versus93/447 released. External24.8%random-game asymmetry/sentinel classifications are not our rerun or strength proof. Released compatibility stays separate from three shadow fixes. STOPPER_CAP=0 is rollback;FRACTION=0 removes penalty. [Receipt/policy](MUSE-REFERENCE-LAB1-RECEIPT.md).

Next safety fix follows [prospective plan](UCI-POSITION-SAFETY-PLAN.md),then resume remaining tuned evaluation port. No release/main/Muse/local engine change.

### UCI Position Safety Candidate Submitted

Fix invalid-position stale search by marking session unusable until valid position/newgame. Preserve actualu64 halfmove metadata while Cozy's internal board counter remains capped100. Add metadata roundtrip/quiet/reset/castle/undo/overflow tests and protocol rejection/recovery/active-worker/high-clock gates. Search/evaluation/time-budget code unchanged;root claim-draw strategy intentionally separate. Verification pending;not an accepted result. [Plan](UCI-POSITION-SAFETY-PLAN.md).

### Formatting Recovery And Portable Takeover

Safety sourcece10692/run49880288410/job153713733944 failed strict rustfmt before runtime checks. Applied hosted formatter output to position.rs,uci.rs tests andhalfmove_metadata.rs;no oracle waived. Replacement full run pending. [HANDOFF.md](HANDOFF.md) now gives verified/pending source,result/job/artifact IDs,next action,openport gaps and ownership/resource boundaries. [CLAUDE-IMPLEMENTATION-GOAL.md](CLAUDE-IMPLEMENTATION-GOAL.md) preserves the full continuous objective and ready-to-share takeover prompt. README/currentgoal link to handoff;maintenance required at every checkpoint. No takeover dispatched or user engines changed.

### Formatted Safety Run And Low-Quota Handoff Rule

Formatted source3528392e9da2009efdd0b093e314bd5c2e31f38b submitted to fullrun49881220959/job153717043590,confirmedlive;not yet verified. Handoff records the exact handle. User adds conditional operating rule:checkfive-hour usage periodically/beforemajorwork;ifremaining<5%,no newwork,minimalcheckpoint(aim<=1 extra percentagepoint,never deliberately>2),prominent Claudehandoffneeded message,thenpausegoalunderthisexplicitpermission. Full rule in CONTINUOUS-GOAL.md,HANDOFF.md,portableimplementationgoal. No account usage/identifiers committed;no schedule or takeover dispatched.

### UCI Safety Verified

Source3528392e9da2009efdd0b093e314bd5c2e31f38b;run49881220959/job153717043590/artifact17041089077 PASS:1170Rust testexecutions,1072frozen exact comparisons,strict/default/feature gates and210component/scale checks. New fail-closed/high-halfmove/overflow/recovery/active-worker tests passed. Normal search/eval/timecode unchanged;rootdrawclaim policy remains separate. [Result](UCI-POSITION-SAFETY-RESULT.md). Updatedhandoff to verifiedsource/no livejob. Next [mobility port](COACH2-MOBILITY-PLAN.md) follows exact minor-v-slider pawn-safety distinction;no mobility code committed yet.

### Low-Usage Handoff Checkpoint

User-authorized low-usage rule triggered. Codex hands off from verifiedsource3528392/run49881220959 SUCCESS;no runningjobs/no unpublishedsource/no mobility implementation. Next COACH2-MOBILITY-PLAN.md;full continuous objective preserved in CLAUDE-IMPLEMENTATION-GOAL.md. HANDOFF.md updated before goal pause. No main/release/default/local changes.

### Coach2 Mobility Port Submitted

Claude takeover session01TbSsjiU22J9HEht3wRpGqw. Sourceef05acd,CI run49898353181 pending.
Implements released evaluateMinorPieceMobility (efc9907) in isolated coach2-eval feature:
- Mobility struct and mobility() function in terms.rs using cozy-chess bitboard attack lookups
- Knights/bishops count geometric pseudo-legal empty+enemy destinations WITHOUT enemy-pawn exclusion
- Rooks/queens additionally exclude enemy-pawn-attacked squares (with correct a/h file edge guards)
- All four default weights=4;output signed White-minus-Black per piece type
- 10 hand-verified unit tests covering symmetry,corner/center knights,blocked bishops,pawn safety exclusion,pin-geometric counting,wrap guards
- 8 independent coordinate/ray oracle tests computing expected values by manual square walking (not cozy-chess attack APIs),covering fixture positions,middlegame,edge files
- --mobility probe and 5 mobility columns (mob_knights/bishops/rooks/queens/total) in --components output
- Python verify_coach2_components.py updated to compare all5 mobility fields against 210 reference rows
- Python test_coach2_components.py updated with distinct-value/mutated-field tests for all21 component fields
- 109 lib tests pass (coach2-eval feature),83 lib tests pass (default features),all integration tests,clippy and fmt clean
Verification pending CI result. Not an accepted result until full gates pass. coach2-eval remains default OFF. No search/evaluation/frozen-guard changes.

### Mobility Port Verified And Claude-To-Codex Handoff Rule

Source ef05acddd842b0763e61e3d186accc9abbd898dd; run49898353181/job153777965887/artifact17048890393 PASS: 210 rows x21 component fields (5 mobility) versus efc9907, 210 scaling rows, 1921 rounding cases, all Rust tests and strict gates. coach2-eval stays default OFF. User adds a mirror of the low-usage rule for Claude: when Claude's five-hour usage has under 10% left, Claude starts no new work, writes a Codex checkpoint in HANDOFF.md and the ledger, pushes with [skip ci], posts CODEX HANDOFF NEEDED: LOW CLAUDE USAGE and stops. Full text in CLAUDE-IMPLEMENTATION-GOAL.md and HANDOFF.md. No usage figures committed. Next: remaining HCE terms.

### Full Released Static Evaluation Submitted
Claude ported every remaining released default evaluation term (opening incl. castling urgency/aborted history, position activity/open files/rook connection/outposts/trapped rook, pawn structure/passed/promotion danger/stopper/advance/distant king, hanging/threat tactics) into isolated coach2-eval full.rs with a --full probe. Local differential check: 0/47-field mismatches on 20,000 JS-generated positions and 56 reference rows; CI verifier extended to all 47 fields x210 rows. Muse lab2 archive read and hashed (receipt), nothing applied. Pending CI; no search/default change, no strength claim.

### Full Evaluation Verified, Coach2 Search Port Submitted
Source b4216fa37b54c80a0b585b4c834633ffa1788819 verified: run49920906484/job153858974387/artifact17058735667 SUCCESS (47 full + 21 component fields x210 rows versus efc9907, all gates). Claude then ported the released fixed-depth search into a new isolated coach2-search feature (default OFF) with a coach2-search-lab probe. Local differential check: 0 mismatches on every observed field (best, score, depth, nodes, leaf nodes, cutoffs, PV, root scores/bounds, stop, 8 pruning counters) over 341 positions up to depth 8. New CI gate compares 37 fixed jobs against the frozen JS. See COACH2-SEARCH-PORT-RESULT.md. Pending CI; clock policy not yet verified; no default change, no strength claim.

### Search Port Verified, Clock Policy Submitted, Muse Lab3 Read
Source d6071e610c17debb1d480b05212ff6169b14e384 verified: run49926223139/job153877656223 SUCCESS (37 search jobs exact on every field versus efc9907, all gates). Muse lab3 (read only, hashes committed) reports exact evaluation on all parseable positions and 110/110 exact search jobs; its 142 evaluation "mismatches" are unreachable FENs that Rust refuses, not field differences. The 110 jobs were reproduced here with the branch's own exporter and verifier. Claude then ported the released UCI clock policy (allocation, soft/hard deadlines, plateau gate, depth-1 shortcuts, movetime) into coach2-search with a --clock probe: 0 mismatches on 1,206 local go commands; new CI gate compares 815 go commands against the frozen UciSession. Pending CI; OpeningVariety not ported; no UCI wiring, default change or strength claim.

### Clock Policy Verified, UCI Front End And Comparison Plan Submitted
Source ac6343bfe2aff0339be530fd9e6dbad233c66d72 verified: run49930805104/job153893527629 SUCCESS (815 go commands exact versus the frozen UciSession clock plans, plus all earlier gates). Claude added an opt-in coach2-uci binary (released protocol, options, 256 MB hash, side-to-move scores) with a gate comparing 327 scripted commands to the frozen UciSession: 316 line for line, 10 timed by shape and legality, the option list. Local PASS. Claude also committed COACH2-COMPARISON-PLAN.md and a separate coach2-compare job (24 held-out paired starts, 8+0.08, independent validation) that runs only on a [coach2-compare] commit. Pending CI; no games played in CI yet, no default change, no strength claim.

### UCI Front End Verified, First Coach2 Comparison
Source 54fd41c verified: run49935406218/job153909479149 SUCCESS (327 UCI commands, 0 mismatches, all gates). The preregistered comparison ran once in job153926431998 (fired from the plan commit's own message, plan already committed): released Coach2 (Node, OpeningVariety off) versus coach2-uci, 24 held-out paired starts, 8+0.08, Hash 256. Independent validation PASS; Coach3 39W/6D/3L, score 0.875, no pair lost. Same algorithm, so the margin is implementation speed at one fast clock. Bounded smoke, not acceptance; no default change. See COACH2-COMPARISON-RESULT.md.

### Step 6 Cycle 1: Incremental Zobrist In coach2_search Pos::make
Profile (callgrind, 12 jobs, release with debug info): eval is_square_attacked 16.7%, full::evaluate 14.8%, State::rehash 8.1%, legal_moves 6.6%, SEE 5.2%, malloc/free ~8%.
Patch: Pos::make now XORs the moving piece, capture, en passant victim, castling rook, side, castling-rights and ep-file keys instead of rehashing all 64 squares. Debug builds still rehash and assert equality after every move.
Transparent evidence (local): debug coach2-search-lab on the 37 CI jobs with no drift assertion; release verify_coach2_search.py PASS against freshly exported frozen-JS references on the 37 CI jobs (2,070,429 nodes) and Muse's 110 lab jobs (2,554,033 nodes), exact depth/nodes/scores/bestmoves/PVs; release lab output on all 147 jobs byte-identical to the unpatched control. fmt, clippy -D warnings (four feature sets) and release tests (123 with coach2-search, 83 default) clean.
CI: verified by run49945312961/job153943439256 SUCCESS (all gates, incl. exact search and UCI parity).
Speed: 147-job lab, 5 interleaved runs each, control mean 13.63 s, patch mean 12.70 s (about 7% less wall time). Same-host, one machine; a measurement, not a strength claim. Default unchanged.

### Step 6 Cycles 2 And 3: Evaluation Attack Lookups And Allocation-Free Piece Lists
Cycle 2: coach2_eval full::is_square_attacked answers with cozy-chess attack tables (pawn, knight, king, bishop/rook rays on the same occupancy) instead of the literal ray scan; the literal scan stays as is_square_attacked_scan and debug builds assert agreement on every call.
Cycle 3: the evaluation's twelve per-call piece-list Vecs are packed into one fixed 64-entry buffer with start offsets (same ascending a8-index order), so evaluation no longer allocates.
Transparent evidence (local): debug lab on all 147 jobs capped at depth 5 with no attack drift assertion; release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs against frozen-JS references; release lab output byte-identical to the unpatched control. fmt, clippy -D warnings (four feature sets), release tests (123 with coach2-search) and debug coach2-eval tests (111) clean.
Speed (147-job lab, interleaved runs): cycle 2 about 3% over cycle 1 (6 of 6 runs faster), cycle 3 about 3% over cycle 2. Callgrind on 12 jobs: is_square_attacked fell from 16.7% to 2.7% of instructions; heap allocation no longer in the top list. Rejected: a single-buffer StagedPicker gave no measurable gain and was not kept.
CI: verified by run49951200215/job153963278808 SUCCESS (all gates).
Next hot spots: full::evaluate body 24.8%, legal_moves 13%, SEE exchange 7.3%, foundation 4.1%.

### Step 6 Cycle 4: Capture-Only Move Generation
Quiescence beyond the quiet-forcing ply and the lazy capture stage in negamax now call Pos::legal_captures (cozy-chess generation masked to enemy pieces plus the en passant square, then the same is_capture filter, same order) instead of converting every legal move; the quiet-check reply count uses Pos::legal_move_count. Debug builds assert both equal the old legal_moves-based results.
Transparent evidence (local): debug lab on 147 jobs capped at depth 5 with no drift assertion and output identical to before; release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; release lab output byte-identical to control; fmt, clippy (four feature sets), tests clean.
Speed: callgrind on 12 jobs 3.787e9 -> 3.511e9 instructions (7.3% fewer). Wall time on the 147-job lab was within noise on this host (11.30 s vs 11.28 s mean of 6). Kept as a deterministic instruction reduction, not claimed as a wall-time gain. CI: verified by run49956586032/job153981176772 SUCCESS. Rejected: a fixed-size SEE gains buffer cut 1.6% of instructions but measured slower in wall time, so it was not kept.

### Receipt: Muse Report 06 Conformance Pack Against coach2-uci
Muse's report 06 pack (built from released 2.0.0, OpeningVariety off where it matters) was run locally against the current coach2-uci build (cycle 4 source, local checker run, not CI). Data only; nothing from the pack is committed.
Clock plans: coach2-search-lab --clock on Muse's 1,308 independent go commands, plans_compare.py 1,308/1,308 exact (Muse had reported the same for ac6343b).
UCI transcripts (check_uci.py, 136 transcripts): 7,377 fields pass. (Correction from Muse report 09: the corrected checker counts 7,410 passing fields on the same build family; the conclusion is unchanged.) Every remaining difference is a known, documented gap, not a behaviour difference on released defaults:
- The four unported options (OpeningVariety, OpeningCaroD5, OpeningWeights, Telemetry) are missing from the option list, and the id line names Coach3 on purpose.
- COACH_* environment switches (search on/off flags, razor margins, env-changed option defaults) are not read; 36 switch transcripts and 1 handshake transcript use them. The 14 switch transcripts that run released default search (including explicit-defaults env) pass every deterministic field.
- Without the Telemetry line, clock budgets are UNOBSERVABLE to the checker, and its mate-in-one and single-move bestmove fields project as missing; replaying those transcripts by hand gives the released moves (b1b8, h1g2), and the budgets are covered by the clock-plan check above.
- OpeningVariety transcripts fail as expected (not ported).
All go depth, position, hash and TT-persistence transcripts on default settings match released 2.0.0 exactly.

### Step 6 Cycle 5: Shared Pawn Maps And Presized Move Buckets
evaluate now builds the pawn attack maps once and passes them to outposts and threats (each rebuilt them before). StagedPicker sizes its forcing and quiet buckets before filling them, which removes the Vec regrowth that callgrind showed at 2.5% of instructions.
Transparent evidence (local): release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; release lab output byte-identical to control; fmt, clippy (four feature sets), release tests (123) and debug coach2-eval tests (111) clean.
Speed: callgrind on 12 jobs 3.511e9 -> 3.429e9 instructions (2.4% fewer); 147-job lab mean 10.90 s -> 10.56 s over 6 interleaved runs (about 3%). CI: verified with the UCI fix by run49961558094/job153997820754 SUCCESS.

### UCI Fix: A Refused FEN No Longer Leaves The Previous Position Searchable
Reported by Muse (report 08 section 5) and reproduced here: after `position fen` with an impossible board (side not to move in check), coach2-uci printed the refusal and `bestmove 0000` but kept the previous position, so the next `go` searched and played a move for the old position. Now a refused FEN marks the session as having no valid position and the next `go` answers `info string No valid position: the last position command was refused` and `bestmove 0000` until a position is accepted. Only FENs that released JS would accept but Rust refuses are affected (an existing documented divergence); unsupported position commands and illegal moves keep released behaviour. The `bestmove 0000` printed after any failing command is kept, because the released stdin loop does the same and the parity gate and Muse's transcripts check it.
CI: verified by run49961558094/job153997820754 SUCCESS (UCI parity gate included). Evidence (local): unit test in uci.rs; verify_coach2_uci.py 327 commands, 0 mismatches against a fresh frozen-JS export; test_coach2_uci.py OK; release tests 123 pass.

### Step 6 Cycle 6: Bitboard Evaluation Setup And Pawn Checks
Js::new fills the a8 mailbox and the piece lists from the 12 piece bitboards (a byte swap turns native bit i into released square i, so each list stays in ascending a8 order) instead of asking color_on and piece_on for all 64 squares. Js also keeps each side's pawns as a8-numbered bits, so pawn_structure's connected test and passed_squares' blocker test are single mask checks instead of scans over the other pawn list. The released quirk that a same-rank adjacent-file pawn with a lower raw index blocks a passer is kept: the mask is the raw index range, not a rank range. Debug builds compare each new path with the literal scan it replaced.
Transparent evidence (local): release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; release lab output byte-identical to control on 147 jobs; debug depth-5 drift run on 147 jobs clean and identical to the earlier debug output; UCI gate 171 answered commands, 0 mismatches; fmt, clippy (four feature sets), release tests (123) and debug coach2-eval tests (111) clean.
Speed: callgrind on 12 jobs 3.429e9 -> 2.874e9 instructions (16% fewer; evaluate's own share 0.97e9 -> 0.46e9); 147-job lab mean 10.38 s -> 9.37 s over 5 interleaved runs (about 10%). CI: verified by run49982521013/job154066735359 SUCCESS.

### Step 6 Cycle 7: Ray Bitboards In The Exchange Evaluator
SEE's exchange keeps an a8-numbered occupancy bitboard in step with its mailbox copy. The bishop, rook and queen attacker scans and the pinned-attacker check (king exposed to a slider) now jump to the first piece on each ray with a ray mask and a lowest or highest set bit, instead of walking the ray square by square. The piece found is the same square the released scan stops on, so attacker choice and order are unchanged. Debug builds check the occupancy bits against the mailbox and each attacker choice against the literal scan.
Rejected again in this cycle: a fixed 65-entry gains array in place of the gains Vec cut a further 2.1% of instructions but measured slower in wall time (10.09 s against 9.94 s, 6 interleaved runs), matching the earlier fixed-buffer result.
Transparent evidence (local): release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; release lab output byte-identical to control on 147 jobs; debug depth-5 drift run on 147 jobs clean and identical; UCI gate 171 answered commands, 0 mismatches; fmt, clippy (four feature sets) and release tests (123) clean.
Speed: callgrind on 12 jobs 2.874e9 -> 2.743e9 instructions (4.6% fewer); 147-job lab mean 10.42 s -> 9.94 s over 6 interleaved runs (about 5%). CI: verified by run49986553488/job154079889426 SUCCESS (head 9d39e3b).

### Step 6 Cycle 8: Clone The Position State In Place
Pos::make cloned the current state into a local, updated it, then moved it onto the state stack: two copies of the board per move. It now clones the top state directly into the stack's next slot (`extend_from_within`) and updates it there, one copy per move. Nothing else changes; the debug Zobrist rehash check still runs on the new top state.
Transparent evidence (local): release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; release lab output byte-identical to control on 147 jobs; debug depth-5 drift run clean and identical; UCI gate 171 answered commands, 0 mismatches; fmt, clippy (four feature sets) and release tests (123) clean.
Speed: callgrind on 12 jobs 2.743e9 -> 2.703e9 instructions (1.5% fewer); 147-job lab mean 9.74 s -> 9.61 s over 6 interleaved runs (about 1.3%). CI: verified by run49986553488/job154079889426 SUCCESS (head 9d39e3b).

### Step 6 Cycle 9: Reuse The Exchange Gains Buffer
SEE's exchange allocated a new gains Vec on every call (about 815,000 allocations on the 12-job profile set). It now reuses one thread-local Vec, cleared at the start of each call; the arithmetic and indexing are unchanged. (A fixed 65-entry stack array, tried twice, measured slower; the reused Vec does not.)
Transparent evidence (local): release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; release lab output byte-identical to control on 147 jobs; debug depth-5 drift run clean and identical; UCI gate 171 answered commands, 0 mismatches; fmt, clippy (four feature sets) and release tests (123) clean.
Speed: callgrind on 12 jobs 2.703e9 -> 2.654e9 instructions (1.8% fewer); 147-job lab mean about 1% lower over 14 interleaved runs (9.40 s -> 9.26 s in the second set of 8). CI: verified by run49986553488/job154079889426 SUCCESS (head 9d39e3b).

### Telemetry Line And Test Clock
The released `Telemetry` UCI option is ported: the option line (in released order, after Clear Hash), `setoption name Telemetry value true|false`, and released `formatTimingTelemetry` printed between the info line and `bestmove` (mode, alloc, soft, elapsed, depth, aborted, stop, gate, deferred, fullmove, boost and, in Scaled plateau-gate mode, gatemin), from a per-`go` timing record that matches released `lastTiming` for clock, depth-one, movetime, depth and no-legal-move answers. Depth-mode elapsed keeps the released `Math.round(Number(elapsedMs.toFixed(2)))` rounding. The `COACH_TELEMETRY` environment switch is not ported (the environment-switch policy is still open).
For tests only, the search can run on a virtual clock (`base + nodes x ms per node`), read at exactly the places the wall clock is read: the hard poll every 1024 nodes, the stability start, the search start and end, the soft check, the plateau-gate minimum and the UCI `go` start. `Search` now also keeps the released stability factor and `SearchResult` the released `elapsedMs`. `coach2-search-lab --vclock` runs one row per fresh UCI session with Telemetry on; `scripts/verify_coach2_vclock.py` checks it against virtual-clock rows recorded from released 2.0.0. In normal play the virtual clock is off and nothing about search changes.
Evidence (local): Muse's 280 virtual-clock fallback rows (report 06 pack: 14 positions x 4 clock `go` strings x 5 node targets, covering soft, hard, plateau, partial-adoption and plateau-gate-deferral stops) match exactly on every field: the info line, the Telemetry line, `bestmove`, nodes, partialAdoptions and stabilityFactor (verify_coach2_vclock.py PASS, 280 rows, 0 mismatches). Two of those rows are unit tests in uci.rs. The check is now a CI gate: `scripts/coach2_vclock_reference.mjs` replays the same 280 jobs (`reference-inputs/coach2-vclock-jobs.tsv`: Muse's positions, `go` strings, ms-per-node values and clock bases) on the frozen 2.0.0 source with the virtual clock, and its output equals Muse's recorded rows on every field; `verify_coach2_vclock.py` then requires the Rust lab to match it (280 rows: 190 soft, 53 hard, 37 plateau stops). Unchanged elsewhere: release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; UCI gate 171 answered commands, 0 mismatches, now also requiring the Telemetry option line; fmt, clippy (the CI feature sets) and release tests (126) clean. CI: verified by run49992446563/job154099125733 SUCCESS (head 6664bf1).

### Step 6 Cycle 10: Reuse Move List Allocations
Every node allocated a fresh legal-move list and up to four picker buckets, and freed them all on the way out (malloc and free were about 5.5% of instructions on the 12-job profile set, most of it from legal_moves and StagedPicker). Move lists now come from a thread-local pool: legal_moves, legal_captures, the quiescence candidate lists and the picker buckets take a pooled list, and a finished picker (on drop) and the quiescence builder hand theirs back, cleared. The picker still fills its buckets in generation order and scores them exactly as before; only where the memory comes from changes.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; virtual-clock rows 280/280; debug depth-5 drift run on 147 jobs clean and identical; UCI gate 171 answered commands, 0 mismatches; fmt, clippy (CI feature sets) and release tests (126) clean.
Speed: callgrind on 12 jobs 2.655e9 -> 2.555e9 instructions (3.8% fewer); 147-job lab mean 9.24 s -> 9.06 s over 6 interleaved runs (about 2%, faster in 5 of 6 pairs). CI: verified by run49992446563/job154099125733 SUCCESS (head 6664bf1).

### Adjacent Kings Refused Instead Of Crashing
Muse report 10 section 5 found that `position fen 8/8/8/8/8/8/4k3/4K3 w - - 0 1` (kings on e2 and e1) passed the board parser, because cozy-chess only checks that the side not to move is not in check. The next `go` panicked in eval (`legal king`, exit 101, no `bestmove`): the side to move could capture the other king, and eval then found no king. Released 2.0.0 searches this position and answers e1e2 (a king capture), which is not a legal chess result, so the port now refuses it like the other impossible boards the parser already refuses: `Pos::from_fen` returns `adjacent kings`, the session prints `info string invalid FEN ...` and `bestmove 0000`, the next `go` answers `No valid position` and `bestmove 0000`, `isready` answers `readyok`, and the next legal position searches normally. Only the opt-in coach2-search position parser changed; the default coach3 binary is unchanged.
Evidence (local): reproduced the panic on bd7881f, fixed output checked by hand, a UCI unit test covers refusal, go, isready and recovery. Unchanged elsewhere: release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; UCI gate 171 answered commands, 0 mismatches; virtual-clock rows 280/280; fmt, clippy (the CI feature sets) and release tests (126) clean. CI: verified by run49992446563/job154099125733 SUCCESS (head 6664bf1). Muse's three further adjacent-kings variants (Black to move, a different square, castling rooks present) are refused the same way.

### User Decisions On Muse's Report 10 Questions (2026-12-17)
Recorded in CLAUDE-IMPLEMENTATION-GOAL.md. Port OpeningVariety (later the same day the user gave this port to Codex, on codex/coach3-opening-variety from 6664bf1; Claude's unfinished local attempt was not pushed); drop the env rollback switches; keep both released draw behaviours until full parity, then fix them as one measured change; drop the unprompted `bestmove 0000` on a refused position (low priority, intentional policy change); no matches until full parity, then the 1,500-game all3 PC pack. Codex's long match finished on branch codex/coach3-long-match: 100 games at 60+0.6 on 38ed55f, Coach3 81W/14D/5L (88%), 0 time losses or crashes, validation PASS (results/long-match-38ed55f-60plus06-100g on that branch; not merged here).

### Step 6 Cycle 11: SEE King Exposure By Magic Lookups
SEE checked every candidate recapture for exposing its own king by walking eight rays out from the king on the mailbox (temporarily moving the piece there and back). It now keeps each side's bishop-or-queen and rook-or-queen sets as bitboards in step with the exchange and asks two magic attack lookups from the king square with the moved occupancy; the piece on the target square is treated as captured, as before. The released ray walk stops on the first piece of each ray, which is exactly what a magic attack set contains, so the answer is the same. Debug builds still compare every least-valuable-attacker choice against the literal scan. Tried first and dropped: precomputed per-side attack maps for the evaluation's attack queries (instructions rose about 0.2%).
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug run of the 12-job profile set (SEE cross-check on) identical to release; virtual-clock rows 280/280; UCI gate 0 mismatches; fmt, clippy (CI feature sets) and release tests (126) clean.
Speed: SEE 1.80e8 -> 1.57e8 instructions (13% fewer); callgrind on 12 jobs 2.555e9 -> 2.538e9 (0.65% fewer); 147-job lab mean 9.59 s -> 9.46 s over 6 interleaved runs (faster in 4 of 6 pairs, within noise). CI: verified by run49998415849/job154118554961 SUCCESS (head d7a21df).

### Step 6 Cycle 12: Piece-Square Sums Kept Move By Move
The evaluation foundation rebuilt the midgame and endgame piece-square sums by walking every piece on each evaluation (about 6% of instructions). The search board now carries both sums in its state and `make` updates them at the same points as the Zobrist key (moved piece, capture, promotion, en passant victim, castling rook); `make_null` keeps them. `foundation` and `evaluate` keep their signatures and still sum from scratch; the search calls `evaluate_with_piece_squares` with the carried sums. Integer sums in a different order are the same integers. Debug builds recompute the sums after every move and inside every evaluation and stop on any difference.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs (drift checks on) clean and identical to release; virtual-clock rows 280/280; UCI gate 0 mismatches; fmt, clippy (CI feature sets) and release tests (126 search, 111 eval) clean.
Speed: callgrind on 12 jobs 2.538e9 -> 2.449e9 instructions (3.5% fewer). 147-job lab wall time 9.56 s both ways over 6 interleaved runs: no measurable change at that sample size. CI: verified by run50003154128/job154134094212 SUCCESS (head f72f45c).

### Step 6 Cycle 13: Picker Buckets In One List
The staged move picker took four pooled lists per node (TT, forcing, priority, quiet), copied each move into one of them and handed all four back afterwards. It now counts the bucket sizes, places the moves back to back in one pooled list (each bucket still in generation order) and scores and sorts each bucket's slice when it is reached, exactly as before. One list per picker instead of four.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs clean, identical to release and to cycle 12; virtual-clock rows 280/280; UCI gate 0 mismatches; fmt, clippy (CI feature sets) and release tests (126) clean.
Speed: callgrind on 12 jobs 2.449e9 -> 2.410e9 instructions (1.6% fewer). CI: verified by run50008390092/job154151485214 SUCCESS (head 0f8ff82).

### Step 6 Cycle 14: Table Used Flags As A Bit Set
The released UCI front end resets both hash tables on every `position` command (`resetEngine`), and the port did that by visiting every slot to clear its used flag and move. At Hash 256 that was about 65 ms per move before the search began, spent while a game clock runs. The used flag now lives in a separate bit set (one bit per slot), so a reset clears a few hundred kilobytes and leaves the slots alone. A slot's fields are only read while its used bit is set, and `store` overwrites all of them, so the stale contents of a cleared slot are never seen; probe, store and replacement decisions are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical to cycle 13; virtual-clock rows 280/280; UCI gate 0 mismatches; a 450-command `position` plus `go depth 2` script gives the same bestmoves and non-timing lines as the cycle 13 build; fmt, clippy (CI feature sets) and release tests (126) clean.
Speed: per `position` plus `go depth 2`, Hash 64: 16.9 ms -> 1.1 ms; Hash 256: 65.4 ms -> 3.9 ms (same script, cycle 13 build versus this one). Lab callgrind on 12 jobs 2.410e9 -> 2.402e9 (the lab builds a fresh table per job, so this barely shows there). Not a strength claim: released 2.0.0 resets its tables the same way, and no match has been run. CI: verified by run50013835505/job154169877527 SUCCESS (head a73eff1).

### Step 6 Cycle 15: Passed-Pawn Lists Held Inline
Each full evaluation built each side's passed pawns as a `Vec`, so every evaluation with a passer paid a heap allocation and a free (about 137,000 frees on the 12 profile jobs). A side has at most eight pawns, so the list is now a fixed eight-slot array with a length, read as the same slice in the same ascending a8 order. The passer test itself and every caller are unchanged; the debug build still compares it with the literal scan.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; release verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical to cycle 13; virtual-clock rows 280/280; UCI gate 0 mismatches; fmt and clippy clean on the five feature sets; 126 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 2.402e9 -> 2.346e9 instructions (2.3% fewer); no heap allocation left in the evaluation. Wall time on the 147-job bench showed no change beyond run-to-run noise. CI: verified by run50020942363/job154193983166 SUCCESS (head 50fefa9).

### OpeningVariety Port Merged From codex/coach3-opening-variety
Codex ported the released OpeningVariety, OpeningCaroD5 and OpeningWeights options to the opt-in UCI front end on codex/coach3-opening-variety (base 6664bf1, tested source 00935d6, CI run50005340913/job154141330646; details in OPENING-VARIETY-PORT.md and evidence/opening-variety-port.json), as the user decided on 2026-12-17. The environment rollback switches are deliberately not ported. Claude merged the branch at 0748551 into codex/coach-3.0 after step 6 cycle 15 with no conflicts and no edits to Codex's files.
Merged-tree evidence (local): lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run identical; virtual-clock rows 280/280; UCI gate 0 mismatches with the stricter exact option-list check; released opening reference 149 cases, 5,252 replies, 81 book cases, 0 mismatches; opening and UCI checker self-tests OK; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged. The book's random draw uses process-seeded RandomState, so its sequence is not 2.0.0's; weights, thresholds and permitted outcomes match. Not a strength claim. CI: verified by run50029034400/job154221683335 SUCCESS (head 431fe99).

### Refused Positions Are Silent (Intentional Policy Change)
The user decided on 2026-12-17 to drop the unprompted `bestmove 0000` that released 2.0.0 prints when a `position` command is refused. In `coach2-uci` a refused `position` (FEN the board parser refuses, touching kings, illegal move, unsupported form) now prints nothing and marks the session as having no valid position; every `go` after it answers `info string No valid position: the last position command was refused` and `bestmove 0000` until an accepted `position` or `ucinewgame`. Released 2.0.0 instead searched the previous or partly applied position. This is not 2.0.0 parity and is not claimed as such.
Oracle: `RefusedPositionPolicy` in verify_coach2_uci.py maps each released two-line refusal to an empty answer and each following `go` to the exact no-position answer; verify_opening_variety.py uses the same rule. Every touched row is listed in the reports under `policyRows`; all other rows are compared exactly as before. Local: UCI gate 327 rows, 0 mismatches, 2 policy rows (x17 illegal move, x18 unsupported form); opening gate 149 cases, 5,252 replies, 0 mismatches, 2 policy rows (case unsupported-position-clears: the refusal and its `go`); new Rust test covers four refusal kinds, repeated `go`, recovery by `position` and by `ucinewgame`; checker sentinel `test_refused_position_policy_is_explicit_and_bounded`; fmt and clippy clean; 133 search tests pass. Search, evaluation, clock, defaults and version unchanged. CI: verified by run50034151746/job154239283583 SUCCESS (head f716d70).

### Step 6 Cycle 16: Check Test By Magic Lookups
The released check test used by move ordering and quiet-move pruning walks rays square by square on the pre-move board. It now uses magic attack sets from the defending king on the same pre-move occupancy: a direct slider check is the moved piece's destination in the king's rook or bishop set, and a discovered check is the first piece beyond `from` (from the king set with `from` lifted, minus the set without) being the mover's matching slider, with `to` not between and nothing between king and `from`. Knight and pawn checks, and every released quirk (the moving piece still counted on `from`, en passant and the castling rook ignored), are unchanged; the debug build compares every call with the literal walk.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical with the drift guard in place; debug search tests 133/133 with the guard; virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval release tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 2.346e9 -> 2.321e9 instructions (1.1% fewer). Not a strength claim. CI: verified by run50042511642/job154268097421 SUCCESS (head b337467).

### Step 6 Cycle 17: Picker Classifies Each Move Once
`StagedPicker::new` classified every move into its bucket (TT, capture or promotion, killer or king evasion, quiet) twice, once to count and once to place, and always copied the list into a second one. It now classifies each move once into a small array, and when the generated list is already in bucket order (no capture, promotion or killer ahead of a quiet move), keeps that list instead of copying it. Bucket contents, their order and the order inside each bucket are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 2.321e9 -> 2.284e9 instructions (1.6% fewer). Not a strength claim. CI: verified by run50048304911/job154287918504 SUCCESS (head 962787b).

### Step 6 Cycle 18: Exchange Skips Empty Slider Rays And Keeps Gains On The Stack
`see::exchange` looked for a bishop, rook or queen attacker by walking up to 16 rays from the target on every step, including the last step, which always finds nothing. It now takes one bishop and one rook magic lookup from the target first: the nearest piece on each ray is exactly what those sets hold, so when no own bishop-or-queen (rook-or-queen) is in the set, the diagonal (straight) rays are skipped. When there is one, the rays are walked in the same order as before, so the chosen attacker is unchanged. The gains list also moved from a thread-local buffer to a 64-entry stack array (each step removes a piece, so the list can never be longer). The debug build still checks every attacker against the literal ray scan.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 2.284e9 -> 2.268e9 instructions (0.7% fewer). Not a strength claim. CI: verified by run50054116782/job154307797430 SUCCESS (head 7fe8bfd).

### Step 6 Cycle 19: Hanging Pieces From One Attack Map Per Side
The hanging-piece term asked `is_square_attacked` once or twice for every knight, bishop, rook and queen, five lookups each time. It now builds one attack map per side per evaluation (pawn attacks by shifts, then one lookup per knight, bishop, rook, queen and king) and tests a bit. A square is in the map exactly when `is_square_attacked` reports it attacked, and the debug build checks every test against `is_square_attacked`. The term's value is unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug eval lib tests 111/111 with the map check; virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 2.268e9 -> 2.216e9 instructions (2.3% fewer). Not a strength claim. CI: verified by run50054116782/job154307797430 SUCCESS (head 7fe8bfd).

### Step 6 Cycle 20: Pawn Attack Maps From Bit Shifts
The outpost and pawn-threat terms used two 64-entry true/false maps of the squares each side's pawns attack, filled pawn by pawn. The maps are now two 64-bit masks made from the pawn bits with two shifts each, masking the a and h files so no attack wraps to the other edge, and shifts off the board drop out just as the released bounds checks skip them. The debug build rebuilds the released per-pawn maps and checks they match. Both terms are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug eval lib tests 111/111 with the map check; virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 2.216e9 -> 2.185e9 instructions (1.4% fewer). Not a strength claim. CI: verified by run50054116782/job154307797430 SUCCESS (head 7fe8bfd).

### Step 6 Cycle 21: Pawn Structure Counts By Bit Masks
The doubled, isolated and connected pawn terms walked each side's pawn list, counting files and testing each pawn. Every pawn of a kind adds the same amount, so each term is that amount times a count, and the counts now come from the pawn bits: doubled pawns are pawns with a pawn above or below on the same file (two file fills), isolated pawns sit on files with no pawn on either neighbouring file (one folded file byte), and connected pawns have a pawn on a neighbouring file at most one rank away (one shifted mask). The debug build recounts with the released per-pawn loop and checks all three counts. The unused per-square neighbour table was removed. The terms are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug eval lib tests 111/111 with the count check; virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 2.185e9 -> 2.168e9 instructions (0.8% fewer). Not a strength claim. CI: verified by run50059067416/job154324794515 SUCCESS (head 424c7e3).

### Step 6 Cycle 22: Quiescence Tests Quiet Checks Without Making The Move
To find quiet moves that give check, quiescence made each candidate move (full state copy, Zobrist and piece-square updates), asked whether the side to move was in check, and undid it. A quiet move (no capture, no promotion) only moves one piece, so `Pos::quiet_move_gives_check` now asks the enemy king's pawn, knight, bishop and rook lookups on the board after the move, with the moved piece on its new square. Castling, where the rook moves too, plays the move on a copy of the board instead. The debug build checks every answer against playing the move on a board copy. Which moves are kept, and their order, are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug search lib tests 133/133 with the check test; virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 2.168e9 -> 2.085e9 instructions (3.9% fewer). Not a strength claim. CI: verified by run50059067416/job154324794515 SUCCESS (head 424c7e3).

### Step 6 Cycle 23: Evaluation Reuses The Piece Counts It Already Has
The full evaluation's foundation (material and phase), bishop pair and endgame scale each counted pieces by counting bits on the board. Without a hardware popcount build flag each count is a software routine. The evaluation snapshot (`Js`) already holds every piece list with its bounds, so it now reads all twelve counts from those bounds once (`PieceCounts`) and passes them to `foundation_with_counts`, `bishop_pair_counted` and `endgame_scale_counted`. The old functions stay as wrappers that count from the board, so the coach2-eval feature evaluator is unchanged. The debug build checks the passed counts against the board's own counts on every call. Values are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug lib tests 111/111 (eval) and 133/133 (search); virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 2.085e9 -> 2.036e9 instructions (2.4% fewer). Not a strength claim. CI: verified by run50065917637/job154348484498 SUCCESS (head 48c7ea4).

### Step 6 Cycle 24: Quiescence Builds Only The Moves It Can Use
Early quiescence plies built every legal move as a released move record, copied the captures into a second list, and then walked the quiet moves for the released candidate test (promotion, castling, a piece starting on a line through the enemy king, or a destination from which the piece attacks that king). `Pos::captures_and_quiet_candidates` now does this in one generation pass. A move is a capture when it lands on an enemy piece or is a pawn's diagonal step (en passant). For quiet moves the candidate test reads each piece's destinations against empty-board lookups from the enemy king (pawn attacks, knight hops, bishop and rook lines), and only captures and candidates are converted. The search still tests each candidate for check as before and keeps captures first, then forcing quiet moves, both in generation order. The debug build checks both lists against the released test over the full move list. Order and values are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug lib tests 111/111 (eval) and 133/133 (search); virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 2.036e9 -> 1.987e9 instructions (2.4% fewer). Not a strength claim. CI: verified by run50065917637/job154348484498 SUCCESS (head 48c7ea4).

### Step 6 Cycle 25: Move Ordering Reads Check Geometry Once Per List
Scoring a move list asked the released check test for every move, and each call looked up the enemy king, its slider lines and the pieces beyond. `CheckContext` now gathers these once per list of four or more moves: the king's knight, pawn, bishop and rook attack sets on the pre-move board, and the squares whose piece, when it leaves, uncovers the mover's slider on that line. A move gives check when its piece (the promoted piece for a promotion) lands in the matching set, or when it leaves such a square for one not between it and the king, which is the released rule exactly, including its pre-move board. Shorter lists keep the per-move test (a threshold of 4 measured best against 2 and 8). The debug build checks every answer against the released walk. Scores and order are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug lib tests 111/111 (eval) and 133/133 (search); virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 1.987e9 -> 1.971e9 instructions (0.8% fewer). Not a strength claim. CI: verified by run50071344804/job154367371181 SUCCESS (head 3001f3f).

### Step 6 Cycle 26: Mobility Pawn Attack Sets From Bit Shifts
Mobility, which the full evaluation shares with the coach2-eval feature evaluator, built each side's pawn attack set by looking up every pawn's two attacked squares. It now shifts the pawn set one rank and one file each way, masking the a and h files so nothing wraps, which is the same set. The debug build checks it against the square-by-square union. Values are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug lib tests 111/111 (eval) and 133/133 (search); virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 1.971e9 -> 1.963e9 instructions (0.4% fewer). Not a strength claim. CI: verified by run50071344804/job154367371181 SUCCESS (head 3001f3f).

### Step 6 Cycle 27: Repetition Tests Stop At Their Threshold
The rule-draw test and the repetition-history test each counted every earlier occurrence of the current position since the last irreversible move, then compared the count with 3 or 2. `Pos::repeats_at_least` walks the same positions in the same order and stops as soon as the threshold is reached, and the rule-draw test now checks the 100-halfmove limit first; both parts are pure, so the answer is the same. The debug build checks every answer against the full count. Values are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug lib tests 111/111 (eval) and 133/133 (search); virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 1.963e9 -> 1.944e9 instructions (1.0% fewer). Not a strength claim. CI: verified by run50078180213/job154391392592 SUCCESS (head a1f24c6).

### Step 6 Cycle 28: Tied Endgame Root Checks Reuse One Table Pair
In winning endgames with at most one non-pawn piece, root tie verification searches each tied move (up to 8 per iteration from depth 6) on fresh main and quiescence tables, and it built both tables anew for every row, filling every slot of a Hash-sized allocation. The first row still allocates the pair; each later row resets the same pair (every `used` bit cleared, age zeroed, then set to the live age), which is all a new table holds that search can read, since a slot is read only while its `used` bit is set. The main tables are restored after each row exactly as before, and peak memory is unchanged. Values are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug lib tests 111/111 (eval) and 133/133 (search); virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: the 12 profile jobs never reach this path (instructions unchanged). Wall time on two depth-9 virtual-clock jobs (KRK and KQK, identical output): Hash 256 about 1.9-2.0 s -> 0.84-0.89 s; Hash 32 about 1.0-1.2 s -> 0.69-0.71 s (two runs each, noisy). Not a strength claim. CI: verified by run50078180213/job154391392592 SUCCESS (head a1f24c6).

### Step 6 Cycle 29 (Dropped): Tie Tables Kept Across Iterations
Keeping cycle 28's spare table pair for a whole `best_move` call instead of one root tie check gave no measurable wall-time change on the KRK and KQK jobs (three runs each), so it was not committed.

### Step 6 Cycle 30: Quiet Exchange Checks Skipped When They Cannot Prune
Shallow pruning of a quiet move compares its static exchange value with -50 x depth squared. A quiet, non-promoting move's exchange is never below minus the moved piece's value: the gain list starts at 0, the first recapture gains the moved piece, and the backward minimax lets the mover stop after it. So when minus the moved piece's value is already at or above the threshold (a pawn from depth 2, a knight or bishop from depth 3, a rook at depth 4), the exchange cannot fall below it and is not computed. The debug build still computes it and checks the bound. Values are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug lib tests 111/111 (eval) and 133/133 (search); virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 1.944e9 -> 1.936e9 instructions (0.4% fewer). Not a strength claim. CI: verified by run50084173170/job154412589798 SUCCESS (head a8aae9b).

### Step 6 Cycle 31: Exchange Skips Attacker Lists With No Candidate Piece
The static exchange looks for the least valuable attacker by walking the pawn, knight and king attacker lists of the target square and reading the mailbox at each entry. It now keeps each side's pawns and knights from before the exchange as bit sets and walks a list only when one of them still stands on a list square (the sets are masked by the live occupancy; only the target square is ever refilled, and it is in none of its own lists). The king list is replaced by one test of the side's own king square, which is the only square that can hold that king. When a list is walked it is walked in the same order as before, and the debug build still checks every attacker against the full scan. Values are unchanged.
Transparent evidence (local): release lab output byte-identical to control on 147 jobs; verify_coach2_search.py PASS on the 37 CI jobs and Muse's 110 lab jobs; debug depth-5 run on 147 jobs identical; debug lib tests 111/111 (eval) and 133/133 (search); virtual-clock rows 280/280; UCI gate 0 mismatches; opening gate 0 mismatches; fmt and clippy clean on the five feature sets; 133 search and 111 eval tests pass. Default binary, features and version unchanged.
Speed: callgrind on 12 jobs 1.936e9 -> 1.907e9 instructions (1.5% fewer). Not a strength claim. CI: verified by run50084173170/job154412589798 SUCCESS (head a8aae9b).

### Draw Policy Fixes (User Decision 3): Mate Before The Draw Rule, Dead Material Is A Draw
Sir's decision 3 (2026-12-17) kept both released draw behaviours until full parity, then asked for them as one measured change; after Muse's report 13 (f716d70) found full parity apart from the chosen changes, he approved updating the changed expected rows by name and running the 1,500-game pack once this passes. The engine change is Codex's (codex/coach3-draw-fixes 262aeed, 46e9f19, d93af9a, applied unchanged on top of b34a0fc):
- A node that hits the 50-move limit or a repetition first asks whether the side to move is mated; a mate scores as a mate, not 0 (main search and quiescence).
- `Pos::insufficient_material` declares K v K, K and one minor v K, and kings with bishops all on one colour dead, and `is_rule_draw` scores them 0 at once. It is deliberately not a fortress solver: two knights, bishop and knight, opposite-colour bishops and anything with a pawn, rook or queen are never declared dead.
Gates, not waivers: every row where Coach3 now answers differently from released 2.0.0 is pinned by suite and id in `reference-inputs/coach2-draw-policy-changes.jsonl` with the SHA-256 of the released answer and the full Coach3 answer (`scripts/coach2_policy_changes.py`). The search, virtual-clock and UCI verifiers compare those rows exactly against the pin, fail if the released answer changes, if a pin equals released or if a pin is never reached, and still compare every other row exactly against released 2.0.0. The pins were written by `scripts/pin_coach2_policy_changes.py` and reviewed row by row; `scripts/test_coach2_policy_changes.py` runs in CI. Codex's report-only inventory step and script are replaced by this.
41 pinned rows: search end-e3 and end-e9 (same move, score, depth, PV and root scores; a few nodes fewer); virtual clock kpk (16 rows, same bestmove, one ply deeper at some budgets) and mate_kq (8 rows, same move and score, fewer nodes); UCI u3, u40, u58, u79, u120, u140, u179, u193, u222, u232, u271, x23, x32, x34, x38 (K+minor v K positions now 0 with tiny trees; x23 mate on the 100th half-move now `score mate 1`; x38 K+N v K now 0). No pinned row is a refused-position policy row.
Muse's 18 draw rows (draw_depth.tsv, run with our lab, compared with report 13's pre-fix output): all 6 pre-fix rows changed the right way (fifty99_mate1, fifty99_mate1_QR and fifty97_mate2 now find the mate; insuff_KBK, insuff_KNK and capture_last_pawn_KBK now 0), and the other 12 keep their score and best move (5 of them search fewer or more nodes because dead or mated leaves stop early: rep3_losing_side, fifty99_pawnpush, fifty100_root, insuff_KNNK and stalemate_trap; insuff_KNNK also shows a different PV; corrected from 6 after Muse report 15). Muse's own assessor is theirs to run.
Muse's 110 lab jobs: 32 rows change, all endgames with K v K, minor-piece or mate-at-the-limit leaves; c_scale.wrongbishop.near now scores 0 (a drawn wrong-bishop ending) and plays c2h7, which gives up the bishop into another draw; the result is the same draw, noted as a style point for later.
Speed: the profile set's output is unchanged; callgrind on 12 jobs 1.907e9 -> 1.924e9 instructions (0.9% more, the material test at each node). Not a strength claim. Default binary, features and version unchanged. CI: verified at 13386fe by run50097451578/job154459785726.

## PGO Release Build (User Approved): Same Moves, About 9 To 15 Percent Faster

The user approved a profile-guided (PGO) release build with a chosen CPU level. `scripts/build_pgo.py` builds in three stages under the target folder (pgo-generate, a training run, pgo-use), so an ordinary `cargo build --release` is untouched. Training is the 147 search lab jobs plus the 24 comparison openings at `go depth 9` with OpeningVariety off. `--cpu` is x86-64-v2 (default, any x86 CPU from about 2009), x86-64-v3 (AVX2 era, Intel Haswell 2013+ and AMD Zen 1+) or native; `--pext` adds the PEXT feature and is only worth it on Intel Haswell+ or AMD Zen 3+ (slow on Zen 1 and 2). Features stay coach2-search; Cargo defaults, version and the default binary are unchanged.
Same behaviour: every PGO build (v2, v3, native with PEXT) gave byte-identical output on every local gate (search, clock, virtual clock, UCI, opening, bench, lab, debug). CI now builds the v2 PGO binaries and runs the search, clock, UCI and virtual-clock verifiers on them against frozen 2.0.0 (step "Build the PGO x86-64-v2 release and require identical parity output").
Speed on one 4-core Intel Xeon 2.3 GHz (AVX2, BMI2), same output in every run:
- UCI, 24 openings plus the 12 profile positions at `go depth 11`, median of 4: base 40.12 s (630,069 nps); PGO v2 36.77 s (687,617 nps, 1.091x); PGO v3 36.08 s (700,628 nps, 1.112x); PGO native+PEXT 34.98 s (722,610 nps, 1.147x). The openings are also in the training set.
- Lab bench, 147 jobs, median of 5 interleaved: base 6.54 s; plain v3 6.41 s (1.022x); PGO v2 6.40 s (1.023x); PGO v3 6.17 s (1.060x); PGO native+PEXT 6.20 s (1.055x).
Not a strength claim; a faster binary only searches deeper in the same time. CI: verified at ac18203 by run50108583200/job154499128438 (normal parity gates and the PGO v2 parity gates both pass).

## Muse Report 15 On ac18203: PASS

Muse's lab validated ac18203 (report 15, relayed by the user): PASS with 0 real differences. Draw checker 6/6 changed correctly and 12/12 unchanged. Control build b34a0fc matches report 14 exactly, so every change comes from f649a0f..13386fe: lab search 32/110 rows, our search 2/37, transcripts 175 plus 32 fields in 8 endgame positions, packs 50 rows, virtual clock 24 rows (the same 24 pins). All 80 changed positions reach dead material within the search horizon. UCI and OpeningVariety verifiers PASS; evaluation and sweep unchanged. The PGO x86-64-v3 build on Muse's Linux VM is byte-identical to the normal release on all fixed-depth search, 1,308 clock plans, virtual clock and all 6 strict UCI packs; cargo 201/0/0. Muse's one correction (5, not 6, of the 12 unchanged draw rows change node counts) was checked by rerunning draw_depth.tsv against report 14's pre-fix output, and Muse is right; the draw-fix entry above is corrected.

## Correction History (User Approved, Muse A1): Pawn Corrhist, Off By Default, For The Pack

The user chose correction history as the first deliberate strength change, tested against ac18203 by the 1,500-game PC pack instead of a pack against 2.0.0 (which would only re-measure speed). New opt-in feature `coach3-corrhist` (`src/coach2_search/corrhist.rs`): a 2 x 16,384 table keyed by side to move and a pawn hash learns (search score - raw static eval) as a moving average (weight min(depth + 1, 16)/256, entries capped at +/-64 cp) and is added to every static evaluation the search reads (reverse futility, razoring, null move, late-move pruning, quiescence stand-pat). No update in check, in singular searches, after a capture or promotion best move, on mate scores, or when the bound does not refute the static eval. It persists across moves and is cleared by `ucinewgame`. The default build, the parity binaries, Cargo defaults and version are unchanged: all local strict gates pass on the default build; the two released-count unit tests are compiled only without the feature.
`scripts/build_pgo.py --corrhist` builds it beside the default PGO build (target/pgo-corrhist-*). CI now also builds both x86-64-v3 PGO pack engines, runs the search and UCI parity gates on the baseline one, and keeps them as the `coach3-pack-engines` artifact with `CORRHIST-PACK.md` (engines, settings, acceptance rule).
Local: on the 37 search jobs at fixed depth corrhist searches 16.7% more nodes and changes 2 of 37 best moves; 24 openings at depth 10 in one game sequence run cleanly. Not a strength claim; the pack decides. CI: verified at a8e16d7 by run50134765153/job154591230137 (default parity, PGO v2 parity, v3 baseline parity, corrhist tests and clippy); pack engines kept as artifact coach3-pack-engines (30 days).

## Correction History Pack Result (User's PC): PASS

The user ran the one-click pack from run50143682560 (engines built at a8e16d7/014bd9c) on his PC: fastchess, 10+0.1, 750 pairs, 8moves_v3, Hash 16, OpeningVariety off, 18 concurrent, 29 minutes. coach3-corrhist-v3 vs coach3-baseline-v3, 1,500 games: +537 -479 =484, 779.0 points, 51.93%. Elo +13.44 +/- 14.31, nElo +16.54 +/- 17.58, LOS 96.74%, draw ratio 33.47%, pentanomial [72, 159, 251, 175, 93]. No crashes, time losses or illegal moves were reported. Verdict under the user's rule (accept above 50% at the 1,500-game cap): PASS. The error bar still includes zero; this is one 10+0.1 sample, not a long-time-control result. Correction history stays opt-in until the user approves making it the default.
fastchess printed occasional "PV continues after threefold repetition" warnings from both engines. Checked on game 524: display only (the printed line is read from the TT and ignores repeats with the game history, as in 2.0.0); the search scores the threefold as a draw. A fix that stops the printed line at a rule draw passes all local gates and waits for the user's yes.

## Correction History Standard In The Match Build; TimeManagerV2 Merged; Printed Line Stops At Rule Draws (User Approved)

The user said yes (2026-12-17) to making correction history standard and to the printed-line fix.
- `scripts/build_pgo.py` now builds the match engine with `coach3-corrhist` by default; `--parity` builds the plain Coach 2 port, which CI checks against every strict gate (PGO v2 and v3). Cargo default features, version and the plain parity binaries are unchanged.
- Codex's codex/coach3-time-mgmt (a296ff7, base ac18203) is merged: TimeManagerV2, default false, plus `scripts/verify_time_manager_uci.py`, which runs the frozen UCI and opening verifiers with only the new option line set aside. With the option off every gate is unchanged.
- `build_pv` stops the printed line once the game would end there (threefold with the game history, fifty moves, dead material). Same 2.0.0 behaviour otherwise; bestmoves, scores and nodes unchanged; no parity row changes locally. New test `printed_line_stops_where_the_game_would_end` (game 524 from the pack) fails without the fix.
- Next pack: coach3-v3 with TimeManagerV2 on vs off, both with correction history, at 10+0.1 then 60+0.6. CI: verified at a4b97b6 by run50166464897/job154702874574 SUCCESS (default, PGO v2 `--parity` and v3 parity gates, TimeManagerV2 contract and samples, match-engine smoke test); pack artifact coach3-tm2-pack (17173235189). Waiting for the user's pack result.

## Time Manager V2 Pack Result At 10+0.1 (User's PC): Near Miss, Retest

Run by the user on 2026-12-17 from coach3-tm2-pack (source a4b97b6): coach3-tm2 (TimeManagerV2=true) vs coach3 (false), both with correction history, fastchess 10+0.1, 8moves_v3, Hash 16, 1,500 games.
- Wins 504, losses 519, draws 477: 742.5 points, 49.50%. Elo -3.47 +/- 12.84, nElo -4.76 +/- 17.58, LOS 29.78%, draw ratio 44.27%. Pentanomial [67, 146, 332, 145, 60].
- Verdict rule: 48 to 50% is a near miss, retested once. The retest is the 60+0.6 launcher (RUN_TM2_PACK_60s.cmd), since time management matters most with more time per move. TimeManagerV2 stays off by default; 3.0 keeps it only if the retest passes.

## Muse Report 17 On codex/coach3-time-mgmt a296ff7: PASS (Safety), Clock Finding

Received 2026-12-18 in checkpoint 14 (reference only; nothing from it was run here). As Muse reports it:
- Option off: byte-identical to ac18203 apart from the one new UCI option line, including the PGO x86-64-v3 build.
- Option on: 0 time forfeits in 320 low-clock probes and 7,637 moves over 114 games (10+0.1, 60+0.6, 60+2, 120+1); fixed depth, movetime and movestogo plans unchanged; V2's extra polling makes hard-limit overshoots rarer (14 vs 536 moves at 10+0.1). A cold K+P race overshoots a 5 to 7 ms plan by up to 47 ms with V2 on or off, inside the 50 ms Move Overhead.
- Clock: at 60+2 every game side ends with at least 40% of the base left, with or without V2 (median 45 s on, 41 s off, of 60); about 62% of moves stop at the plateau gate. This agrees with Claude's own 1+1 and 3+2 measurements on claude/coach3-king-safety: the allocation and the plateau gate, not V2, decide how much clock goes unused.
- The PC pack at 10+0.1 gave 49.50% (near miss); the 60+0.6 retest decides whether V2 joins 3.0.

## Coach 3.0 Scope (User Decision 2026-12-18)

The user wants 3.0 to be basically the Rust port, tagged once the 60+0.6 TimeManagerV2 retest finishes ("probably", so the tag still waits for an explicit OK). 3.0 = the Coach 2.0.0 port plus pawn correction history (standard after its pack passed), and TimeManagerV2 only if the retest passes. KingSafety, NonPawnCorrHist and ClockUse stay off by default on their own branches as 3.1 candidates; NNUE is 4.0. Draft tag and release plan: RELEASE-3.0-PLAN.md (nothing in it done yet).

## Time Manager V2 Retest At 60+0.6 (User's PC): Rejected, Stays Off

Run by the user on 2026-12-18 from coach3-tm2-pack: coach3-tm2 (TimeManagerV2=true) vs coach3 (false), both with correction history, 60+0.6, 1,500 games. Wins 474, losses 515, draws 511: 729.5 points, 48.63%. Elo -9.50 +/- 13.69, nElo -12.21 +/- 17.58, LOS 8.67%, draw ratio 37.60%, pentanomial [82, 164, 282, 157, 65]. This was the one retest after the 10+0.1 near miss (49.50%), so TimeManagerV2 is rejected for 3.0: it stays in the code, off by default.

## Coach 3.0.0 Release (User Approved 2026-12-18)

The user said "Tag 3.0" on 2026-12-18. Version changed from 3.0.0-dev.1 to 3.0.0 (Cargo.toml, Cargo.lock, tests/uci.rs) and README.md updated; no engine code changed. 3.0.0 = the Coach 2.0.0 port plus pawn correction history in the match build; TimeManagerV2, KingSafety, NonPawnCorrHist and ClockUse are off or not built. CI run 50215331563 on 9a2d34d failed only at the disabled root-boundary guard, which pinned the version string to 3.0.0-dev.1; the guard now pins the user-approved 3.0.0 (the `default = []` check is unchanged; this follows the approved version change and waives nothing). The v3.0.0 tag goes on the follow-up commit once Coach 3 Correctness passes on it.


## 2026-12-18 - Scoped 3.1 RC HOLD

This is **codex/coach3.1-rc**, a scoped release-candidate HOLD branch from c9578b6a66c74c3d269db01d9be2b978589b0379, not authorization to continue work on codex/coach-3.0. The historical instructions below are retained only as prior-project context.

Default: released pawn correction + original bbfcf84 king safety ON. TimeManagerV2 OFF; OpeningVariety unchanged. No NPH, no G2. Full suites pass: default 215 / pawn-only 209 / plain-parity 209 / bare 146. No numerical snapshot refreshes. Exact original KS pack parity at requested depth 10: 37 corpus + 20 STS rows, identical moves/scores/nodes/PVs, with additional ordinary/PGO and explicit-off checks.

Verified engine source 218fe81a824c5afd5afe1f7da41641503592d691. Full tests CI 50322041341; Windows verify + PGO CI 50323048650. See [RC report](results/rc/REPORT.md), [raw summary](results/rc/summary.json), [snapshot changes](results/rc/SNAPSHOT-CHANGES.md) and [draft notes](Coach-3.1.0-release-notes-DRAFT.md).

HOLD: require KS 60+0.6 PASS plus Sir's explicit tag authorization. No tags, release, protected-branch changes or version promotion. Do not launch matches, resume continuous improvement, merge experiments or treat STS as an acceptance gate. Version metadata remains at base 3.0.0 pending authorized release preparation.


Non-pawn half-weight is rejected by Sir's 60+0.6 result (47.7%, -16.0 +/- 14.2 Elo, 1,500 games), following 49.07% at 10+0.1. Its separate branch was preserved; cp 63/62 fix withdrawn. No non-pawn code was imported here.


## 2026-12-18 - Opt-in G2 on frozen RC

## Current G2 Experiment Branch - HOLD

This is codex/coach3.2-g2, NOT the frozen RC or release-prep branch. Base dca6839392a6521b7975cacc4c9b3629dd5a624d. See G2-ON-RC-HANDOFF.md and results/g2-on-rc/REPORT.md.

Only G2 medium is added, off by default. Full tests 215 off / 219 on / 209 plain parity passed. Current RC pack output is byte-identical with the feature off: 37 search / 815 clock / 280 virtual clock / 327 UCI commands plus RC57 at requested depth10. Exact counts and any unresolved older shorthand are documented, not relabelled.

Pack CI 50341651910 is green. Artifact coach32-g2-pack contains the two PGO v3 engines and held 1500-game scripts (10+0.1 and60+0.6; Hash16, concurrency18 like KS). Exactly 20 CI smoke games ran: candidate 7 wins, 3 draws, 10 losses; no time losses/crashes/illegal moves. This is NOT a strength acceptance result.

Do not start a real pack until Sir's KS60 passes. Do not change RC/main/codex/coach-3.0/v3.0.0 or create a tag/release/merge. Do not resume the historical continuous goal below. The separate release-prep branch contains no G2.



# 2026-12-18 - Sir Approved Current G2 Gates; Final 10s Pack

## Current G2 Pack Checkpoint - 2026-12-18

Branch: codex/coach3.2-g2 only. Frozen control RC: dca6839392a6521b7975cacc4c9b3629dd5a624d (pawn correction and KingSafety ON). Only G2 medium is added, OFF by default; candidate binary enables it. No default or protected-branch changes.

Sir explicitly approved the current 37 search / 815 clock / 280 virtual-clock / 327 UCI-command / RC57 gate. Older Muse 110/16/18 fixtures are NOT required for this pack; Sir reports validation in Muse report 20 and Muse will rerun them if this becomes a 3.2 candidate.

Fresh proof [50354700170](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50354700170), source 545db6fa1d36891ea8649f842df57504d98b80e1: feature-OFF, KS-ON vs unmodified RC dca6839, all five complete outputs byte-identical. Explicit bestmove/score/nodes/PV paired comparisons: 37 search rows and RC57, zero differences. Guard absent from compiled feature list; pawn correction and KS present in both. Full unfiltered tests [50338989776](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50338989776): 215 off / 219 on / 209 plain parity; fmt and Clippy green.

**Use final artifact [coach32-g2-10s-pack](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50355775234/artifacts/17254025563)** from green [50355775234](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50355775234), packaging source 44bc2dae2ee3630f736d5e02bec634c9a251153d. It supersedes the old held ZIP and its obsolete missing-Muse gate. Inner ZIP SHA-256: f46570427edc247e19d42d2e3e8808dcd352372ead251af97b9fd46d029d3c11.

Extract into a fresh folder. Run RUN_G32_G2_PACK_10s.cmd only after Sir's KS 60+0.6 PASS. 1,500 games / 750 colour-reversed opening pairs, 10+0.1, Hash16, concurrency18 like KS, fastchess and the pinned 8moves_v3 book reused from the PC. Both engines PGO x86-64-v3, KingSafety=true, TimeManagerV2=false, OpeningVariety=false. Launcher retains KS60PASS confirmation, engine/book hashes, resume and pentanomial output. Expected 30-90 minutes, hardware-dependent. Candidate acceptance: >50% pass; 48-50% one retest; <48% reject.

Existing smoke [50341651910](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50341651910): 20 games at 10+0.1, concurrency4, 10 paired starts; candidate **7 wins / 3 draws / 10 losses (42.5%)**, zero time losses/crashes/illegal moves. Legal replay and pairing passed. Startup/completion evidence only, not strength acceptance. Final packaging verified the same engine hashes; no rebuild, smoke reroll or real 1,500-game run.

No tag/release/merge. Do not touch main, codex/coach-3.0, v3.0.0, frozen RC or release-prep. The verified 3.1 kit is unchanged and remains on HOLD. Historical instructions below do not authorize continuous work.



## 2026-12-18 - G2 Pack/3.1 Equivalence And PV-Only Candidate

Work only on codex/coach3.2-g2-pvdelay; no rebase or protected writes.
Actual packed Windows control matches published3.1.0 EXE on search37+RC57 except version identity; source32files differ only by G2 runtime hook/tests, own version and PGO feature flag. Not literal release ancestry. Proof CI50382941822.
Original KS-OFF Hash64 hist-g11_9 mate-score11->12 reproduced, but G2 completePV12 vs pawn none through13; no mate-band overflow. Pack KS-ON Hash16 has different PV problem: score mate11, TT-reconstructed line incomplete. Trace50385346095 identifies exact-mate overwrite by bounds and hash collision.
New corrhist-mateguard-matepv OFF by default: bounded reconstruction-only exact-mate cache, no search probe/order/cutoff change, fully replay/score-distance-checked fallback. Verified source3eae3ea94be410c0daab0d9067cda2be3dd7bbc7, final CI50388225368 SUCCESS. Default215 / medium219 / cache222 full tests, fmt/Clippy pass. Exact G2-OFF37/RC57/815/280/327 parity toRCdca6839.
Hash16 target depth11-13: incomplete17/17/4plies -> legal14ply mate, identical best/score/nodes. Frozen100: score100equal vsG2, fullPV99equal/1earlier/0later (mixed-02612->11).37 sweep same first events;691 mate observations +444 UCI rows identical search fields/nodes. Timings descriptive:100 -0.90%,37 +0.62%, alternating Hash16 target +0.46%.
Keep as PV-quality candidate only, NOT a strength change or fix for original mate-score delay. Prior raw-threshold relaxation remains REJECTED. Parked G2@50aea55, both release tags, release kit and all defaults unchanged; no games or new pack. Stop pending Sir.
See results/g2-pvdelay/REPORT.md and committed source/Windows/context/trace/micro/final summaries.
