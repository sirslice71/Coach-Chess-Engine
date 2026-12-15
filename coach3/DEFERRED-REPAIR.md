# Deferred Heap Repair Experiment

Status: implementation awaiting cloud evidence. Disabled by default.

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
