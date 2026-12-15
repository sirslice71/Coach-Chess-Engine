# Isolated Quiescence Sorting Filter

Status: cloud validation pending. The existing `q-tactical-ordering` feature
remains disabled by default; this work changes validation, not engine logic.

## Hypothesis and Isolation

The original quiescence search sorts all legal moves, then ignores quiet moves
outside check. The flag compacts the list to the exact same tactical predicate
before sorting. It must preserve the searched sequence, including promotions
and en passant. Full legal generation and terminal/draw/stand-pat/ply-cap tests
still precede filtering. In-check quiet evasions must never be removed.

Unlike the earlier combined-throughput profile, this run isolates only the
sorting filter. It excludes `q-check-eval`, `eval-tables`, both heap flags,
new pruning and clock-policy changes from the primary candidate comparisons.
The second context adds only the existing PVS/history/movetime-reserve baseline.

## Gates

The shared historical harness `scripts/verify-lazy-ordering.ps1` now accepts
`-Experiment` and `-MeasureDepth`. The original lazy and deferred modes remain
available; they are not rerun as standalone experiments for this candidate.

Cloud invocation:

```powershell
.\scripts\verify-lazy-ordering.ps1 -ReferenceRoot ..\.coach3-reference\coach3 -OutputDirectory artifacts\throughput-cloud -Cloud -Experiment q-tactical-ordering -MeasureDepth 5
```

- Frozen reference source `8955614f62dc195717c0a65777f275bfa1a17e56`.
- Full default, history, filter-only and history+filter release suites and
  strict Clippy. Existing tactical-compaction, max-ply, mate/rule50, root-filter,
  node-interruption, TT/history-state and lifecycle sentinels remain enabled.
- 240 exact UCI comparisons: four preservation pairs, 20 fixtures, depths 3/4/5.
  Nodes, raw scores, bestmoves and legal PVs must match without rebaselining.
- Instrumentation must preserve search fingerprints and all non-targeted
  counters. Only `order_keys` may drop; it must not increase in any fixture
  and must decrease in aggregate in each context. Evaluation calls, generated
  moves, ordering calls, TT/PVS and history-teaching counters must match.
- Heap counters must remain zero. All-feature/reference-ordering compatibility
  still tests interactions separately from the isolated primary comparisons.

Depth-5 profile/diagnostic data are not directly comparable with the historical
depth-3 combined profile or depth-4 heap timings. The old combined 86.4% key
reduction is motivation only, not this flag's executed standalone result.

## Diagnostic Timing

All builds/tests finish before serial uninstrumented corpus repeats. One warmup
is excluded, followed by six measured rounds with role order alternating.
The report preserves each round's validated fingerprints, total internal search
times, ratio range and number of pairs shorter than 10 ms. Depth 5 is specified
before results to reduce the earlier dominance of tiny timing samples.

Shared-runner timings remain descriptive (`timingEligible=false`), not an idle
hardware speed guarantee or Elo estimate. No candidate is enabled by default,
no local work is allowed, and no strength match is justified by a counter
saving alone. Reports exclude binaries and expire after seven days; durable
results will be appended here and to the improvement ledger.
