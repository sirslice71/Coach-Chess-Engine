# Deferred Heap Repair Experiment

Status: correctness/work-reduction verified; no speed acceptance. Disabled by default.

## Hypothesis

The original lazy picker repairs the remaining heap immediately after emitting
a move. If that move causes a cutoff, this repair has no consumer. Feature
`lazy-deferred-repair` (which enables `lazy-ordering`) delays the repair until
the next move is requested. Initial key snapshots and initial heap construction
are unchanged. This is not a new move-ordering policy or chess-pruning rule.

A dirty flag exists only in feature-enabled builds. The pending root is repaired
before the next extraction; zero/singleton heaps require no repair. Dropping a
picker at cutoff may abandon an unrepaired tail because no caller consumes it.
The emitted prefix and existing history updates must remain identical.

## Gates

- Existing prefix/capacity/frozen-key, root-filter, history-table and interrupted
  search tests remain enabled.
- New pause/resume tests check every prefix of a 64-entry list.
- A feature-specific test proves the first pick does no repair comparisons and
  the next request repairs correctly, including singleton/exhaustion behavior.
- Default, history, heap and deferred variants pass full release suites and
  strict Clippy. All-feature reference-ordering compatibility is exercised.
- 320 exact UCI comparisons at depths 3/4 cover frozen source preservation,
  eager/heap equivalence and immediate/deferred equivalence, with/without history.
- The frozen source is `8955614f62dc195717c0a65777f275bfa1a17e56`, whose heap
  implementation and correctness gates previously passed.
- Instrumented variants must preserve existing operation counters, node counts,
  raw scores, bestmoves, legal PVs and history teaching. Deferred heap comparisons
  must not increase in any fixture and must decrease in aggregate.

The shared harness is `scripts/verify-lazy-ordering.ps1 -DeferredRepair`.
Its original mode remains available for historical reproduction. New diagnostic
pairs compare deferred repair with immediate heap repair and with full eager
sorting, both without history and with PVS/history/movetime reserve.

## Interpretation and Boundaries

Six alternating measured repeats follow an excluded warmup after all builds
finish. Shared-runner timings remain descriptive only; short cases, ranges and
all raw rounds are reported. A counter saving alone is not a CPU/strength gain.
The new dirty flag and branch could offset the saved work.

No local commands, file changes, builds, matches or synchronization are part
of this cloud experiment. Main, Coach 2.0/Muse, version and releases are untouched.
New behavior remains disabled even after a correctness pass. No strength match
is justified unless subsequent evidence shows a promising usable improvement.

## Cloud Outcome (2026-12-15)

Code commit: `c21d345d9bdf14c7e444eefe6c82d4b7cd16812f`.
[Successful run](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49630808574);
[reports](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49630808574/artifacts/16923993235).
The job passed 638 test executions: 76-test non-deferred release suites,
77-test deferred release suites, repeated default gates and 28 compatibility
library tests. Formatting, strict Clippy, harness checks and 320 exact
depth/node/score/bestmove/PV comparisons passed. No test was ignored or waived.

| Profile | Immediate comparisons | Deferred comparisons | Reduction |
|---|---:|---:|---:|
| Base heap | 1444457 | 1320647 | 8.57% |
| PVS/history heap | 1218999 | 1104416 | 9.40% |

Comparisons did not increase in any fixture. Nodes, generated moves, key calls,
emitted prefixes, existing profile counters and history teaching were preserved.

| Timing comparison | Median control/candidate ratio | Repeat ratio range | Candidate faster |
|---|---:|---|---:|
| Immediate heap vs deferred | 1.0151 | 0.9748-1.1242 | 5/6 |
| PVS/history immediate heap vs deferred | 1.0421 | 1.0021-1.1055 | 6/6 |
| Full eager sort vs deferred | 0.9738 | 0.9384-0.9891 | 0/6 |
| PVS/history full eager sort vs deferred | 1.0060 | 0.9712-1.0483 | 3/6 |

The deferred variant improves the immediate-heap diagnostic, but base full
sorting still wins all six measured repeats (median implies about 2.7% longer
deferred time). Against PVS/history full sorting the result is effectively flat.
Most cases are short: measured comparisons contain 72, 79, 72 and 79 sub-10 ms
pairs respectively, out of 120 per comparison. Shared-VM noise, short cases
and corpus limits preclude hardware-speed or Elo claims.

Decision: keep disabled; do not promote or spend a strength match on it yet.
This closes the repair-deferral hypothesis with a verified operation reduction,
not an accepted playing-strength improvement. Next investigate the standing
quiescence-only sorting filter, which has stronger prior work-reduction evidence
but lacks standalone timing in the current PVS/history context.

The result-entry commit is documentation-only and skips redundant CI. Compiled
sources and workflow definitions remain those of the successful code commit.
