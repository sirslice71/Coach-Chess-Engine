# Quiescence Legal-Probe / Deferred Buffering Plan

Status: correctness verified; conditional history-context timing signal only. Disabled and not accepted.

## Evidence and Hypothesis

The isolated filter, tables and unused-check-eval paths have completed
independent/incremental cloud gates. The filter was the largest clear hosted
signal; table arithmetic added a consistent incremental signal. The check-eval
skip removed about 9-10% of calls but only showed about 1.5-2.3% throughput
gain. Do not repeat unchanged experiments or infer proportional speed from
operation counts.

The current quiescence path still builds a complete legal MoveList before
terminal/draw/static/stand-pat checks. Many stored quiet moves are later
discarded. Hypothesis: a short-circuit legal-move existence probe can preserve
terminal detection without constructing the full move buffer; construct only
the already-searched tactical subset if a non-check node actually needs it.

This may add generator calls and lose time. Measure rather than assume.

## Proposed Opt-In Change

- New `q-legal-probe` Cargo feature, absent from default features.
- For non-check quiescence, probe for any legal move using the existing
  cozy-chess callback's early-stop facility. No legal move still means
  stalemate, never infer this from an empty tactical subset.
- Retain terminal-before-draw priority and the current static evaluation,
  maximum-ply fallback and stand-pat decisions in the same semantic order.
- Only after a non-check node needs child searches, fill a buffer with the
  exact current `is_tactical` predicate. Do not add SEE, delta/futility,
  depth truncation, new pruning or a new definition of captures.
- In check, retain full legal move generation and every quiet evasion.
- Keep both modes independently callable in unit tests, preferably one shared
  quiescence implementation with a compile-time boolean. Avoid duplicated
  search bodies that could drift apart. Normal builds select false.
- Safe fixed-capacity MoveList construction only; no unsafe/uninitialized
  storage, make/unmake rewrite, external engine code or dependency change.

## Counter Semantics

Measure actual legal-generator invocations and callback move inventories,
including the early probe. Do not label fewer retained moves as fewer legal
moves generated. A tactical constructor may still enumerate all legal batches.

Add a precise buffered-move-append counter covering ordinary and tactical
buffers, plus legal-probe counters. Buffer appends must not increase in any
fixture and must decrease in aggregate in each primary context. They do not
count compiler-emitted array initialization or claim physical bytes saved.
Generator calls/inventories may legitimately change; classify those changes
explicitly instead of exempting unrelated search/history/eval counters.

## Required Gates Before Timing

- Frozen full-generation/filter behavior as independent oracle.
- Exact legal/tactical sequences on special-move fixtures and deterministic
  legal walks: promotions/underpromotions, EP/pinned EP, quiet-only positions,
  stalemate, mate-before-rule50, check-only quiet evasions and ply-cap cases.
- Same-source old/new quiescence modes: equal scores, nodes, legal PVs and
  balanced repetition/history state across ordinary, draw and interrupted
  searches. No terminal or draw result changes.
- Full strict formatting/Clippy, release suites, compatibility, root-filter,
  interruption/recovery, TT/history, mate-distance and UCI lifecycle sentinels.
- Primary incremental control is `q-tactical-ordering,eval-tables`, with/
  without PVS/history/reserve; add only the new probe feature. Exclude the
  smaller check-eval skip from primary comparisons to keep one treatment.
- Keep existing 496 fixed/walk comparisons against matched pinned and
  same-source controls. Also explicitly compare actual empty-feature default
  and ordinary history builds to pinned source: 120 fixed-corpus plus 128
  walk comparisons. Total 744, with the unchanged seed/depth policy.
  This is needed because the shared quiescence implementation changes source
  even when the new feature is disabled.

Only then collect serial alternating uninstrumented repeats with per-position
time shares/short-case limits. Shared-runner timings remain descriptive.
Counter savings or correct searches alone cannot establish a useful speedup.

## Next Decision

If neutral/slower, leave the feature disabled and record the failed hypothesis.
If promising, keep it opt-in and broaden evidence before promotion. Do not
change engine defaults, evaluation knowledge, clocks, versions, main, Coach 2.0,
Muse's files or local engines. No match is part of this probe. Current results
and this plan live only on the authorized Coach 3 branch.

## Prepared Implementation and Additional Bias Guard

One shared `quiescence_impl<const PROBE: bool>` selects the path at compile
time; ordinary builds choose false. The true path uses an early legal callback
probe, then constructs only the existing tactical subset after stand-pat/ply
checks. Check nodes retain their full legal buffer. No unsafe storage or new
capture policy. The already-filtered candidate avoids redundant compaction.

Four new unit tests cover generator/subset equivalence on fixtures and seeded
walks, exact mode scores/nodes/legal PVs and ply caps, interruption/history
unwinding, and unused buffers versus quiet check evasions. Existing sentinels
remain active under full compatibility, including the other opt-in features.

Two profiling columns are added: `buffered_moves` counts retained move-buffer
appends; `q_legal_probes` counts early probes. Existing `gen_calls` and
`generated_moves` include every actual call and legal callback inventory,
even inventory that was never stored. Only these generation/append/probe
fields may differ for this experiment. Every other counter must match, and
append counts must decrease in aggregate without a per-fixture increase.

The harness retains 744 predeclared comparisons and adds a timing bias guard:
in addition to same-source control/candidate pairs, directly compare the
pinned pre-refactor filter/table controls against the candidate. Also measure
pinned versus new ordinary default/history source with the flag disabled.
These six paired diagnostic comparisons prevent a slower refactored control
from masquerading as an optimization. All use the same runner, fixed corpus,
one excluded warmup and six alternating measured rounds after compilation.
No shared-host timing becomes authoritative acceptance evidence.

The manifest records all complete feature contexts, source hashes (including
`position.rs`) and binaries. Default features remain empty; no version,
clock, weights, Coach 2.0, main or local files change. First cloud validation
must pass before any outcome or speed claim.

## Initial Gate Repair

Source `cf5ee06d04b2a9ba666c9d6ae460520e8a8c3133`,
[run 49662163582](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49662163582),
stopped at rustfmt wrapping for two new profile assertions. Apply the exact
reported layout and rerun all gates. No assertion, seed or comparison was
changed or waived; no runtime/timing result exists from that stopped run.

## First Completed Gate and Bias Concern

- Source `361b4b81e61c1ee315570069e959079e9f2df158`; [run 49680165652](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49680165652) passed 540 engine test
  executions, 14 preflight cases, strict lint/format, all 744 exact comparisons
  and all profile/append gates. No legal/search/history/PV change was found.
- Buffer appends fell 91.79% base / 91.13% history, without a per-fixture
  increase. Generator calls rose (2398328 to 3319498 base; 1211206 to 1570343
  history), while callback move inventories fell. These are different metrics.
- Same-source diagnostic median ratios: 1.318268 base / 1.372753 history.
  Pinned-control/candidate ratios: 1.258144 / 1.304449, faster6/6 each.
- Crucially, disabled ordinary-default ratios were 0.964915 / 0.967899,
  candidate faster0/6 each. This is a consistent roughly 3-4% hosted slowdown,
  despite exact behavior. Shared-VM limits do not justify ignoring the guard.
- Decision: correctness verified, not accepted. A faster refactored baseline
  must not be assumed, and the larger same-source ratios cannot stand alone.
  Keep the new feature disabled and investigate the optional buffer representation.
- Full first-run [derived evidence](evidence/q-legal-probe-first-20261215.json)
  includes all six comparisons and inventories; expiring report-only
  [artifact 16946917796](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49680165652/artifacts/16946917796)
  contains no executable files.

## Representation Follow-Up

Replace the shared implementation's `Option<MoveList>` with a plain MoveList.
The false compile-time mode then has the original direct full-buffer path,
without the optional tag/unwrap. The true mode still probes first and fills
only the tactical buffer after stand-pat/ply checks; safe empty storage is not
counted as an append or assumed free at the machine-code level. No unsafe
uninitialized storage, semantic change, seed/depth adjustment or gate waiver.

Rerun the same 744 comparisons, all suites/counters and six paired timing
contexts. This is a testable representation hypothesis, not a confirmed cause
or an accepted fix for the disabled-default diagnostic slowdown.

## Plain-Buffer Follow-Up Result

- Source `214523a97ca770618a92ef2cde840b5327cf330b`; [run 49684005948](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49684005948) passed the same 540 tests,
  14 preflight cases, 744 exact comparisons and every counter gate.
- Identical deterministic append/generator inventories to the first run.
  New hosted same-source ratios: 1.066325 / 1.111999; pinned-control ratios
  1.043203 / 1.085731, faster6/6. Base Italian was effectively flat against
  pinned control. Do not compare these host-specific ratios with the first
  run as if they isolated a representation effect on the same machine.
- Disabled-default ratios remain 0.982357 / 0.985165 (faster0/6 and 1/6),
  roughly 1.5-1.8% slower. This is still a diagnostic concern, not acceptance.
- Full [derived evidence](evidence/q-legal-probe-plain-20261215.json) and
  expiring [artifact 16948687804](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49684005948/artifacts/16948687804)
  preserve all six paired contexts. No default or feature promotion.

## Next Isolation - Profiling Storage

The two new counters had enlarged the always-present SearchProfile even in
uninstrumented ordinary builds, potentially changing hot Searcher layout.
Restore the original SearchProfile definition exactly and keep the extension
in a separate QuiescenceProfile field compiled only with `profile`. Its
getter returns zero values outside instrumentation; benchmark columns and
counter semantics stay unchanged. Add reset/zero-state assertions to the
existing profiling sentinel. No per-node uninstrumented instrumentation state.

This isolates profiling storage rather than changing move policy, source
buffer representation, seeds, depths or thresholds. The cause of the disabled
slowdown remains unproven. Rerun all 744 comparisons and the same six timing
contexts; keep the feature disabled and unaccepted until this concern is resolved.

## Profiling-Storage Isolation Result

- Source `422e88b94ebd0529e95f22e56008c4a59b46c1c8`; [run 49688181243](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49688181243)
  passed 540 engine test executions, 14 preflight cases, all 744 exact
  comparisons, strict formatting/Clippy and every profile/inventory gate.
- Append and generator inventories match the preceding probe runs exactly.
  The original SearchProfile definition was restored; new storage is compiled
  only with profiling. Zero/reset assertions passed.
- Same-source control/candidate ratios: 1.043723 base / 1.107317 history,
  faster6/6 each. These do not replace the pinned-baseline check.
- Pinned controls: base ratio 1.006413, range 0.997664-1.032804, faster5/6;
  only eight per-position medians faster and 12 slower. Approximately flat,
  mixed diagnostic evidence, not an accepted general speedup.
- Pinned PVS/history control: median ratio 1.082593, range 1.069428-1.124873,
  faster6/6; 14 per-position medians faster and six slower. A promising
  context-specific signal, not an Elo or universal engine-speed claim.
- Disabled-default median ratios: 0.995191 / 0.995144, faster1/6 each;
  ranges cross one (0.976987-1.006150 and 0.988913-1.013783). Near-flat
  aggregates on this host do not prove no regression, particularly given
  the per-position skew. No threshold is invented after seeing these results.
- Do not infer that profiling storage caused the earlier slowdown or that its
  removal fixed it: those runs used different hosted machines/scheduling.
- Durable [derived JSON](evidence/q-legal-probe-profile-isolation-20261215.json)
  preserves all six timing contexts and inventories. Expiring report-only
  [artifact 16950935995](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49688181243/artifacts/16950935995)
  excludes executables.
- Decision: retain the feature disabled/unaccepted. The filter/table stack
  remains the better-supported generic candidate. For this probe, the next
  useful evidence is a preregistered, same-host ablation of reference,
  pre-probe, Option/plain and profile-storage forms in the history context,
  plus disabled-default controls. Do not repeat an unchanged run, cherry-pick
  hosts, or relax preservation gates. Hardware-sensitive acceptance waits.

This result was recorded during an explicit manual continuation. The automatic
Codex goal remains usage-limited; recording does not restart it or schedule
unbounded cloud work. No new workflow was launched for this evidence-only edit.
