# Isolated Evaluation Table Cloud Gate

Status: prepared; no new outcome assumed.

## Hypothesis

The existing opt-in `eval-tables` flag replaces repeated material/piece-square
arithmetic with compile-time lookup tables for exactly the same formulas.
It does not add evaluation knowledge. The independent arithmetic oracle tests
all 768 piece/square/color entries, full fixture/walk evaluations, phase caps
and promoted material. Search nodes, scores and selected moves must not change.

The earlier combined-throughput result does not isolate this flag's benefit.
The separately promising quiescence filter is deliberately excluded from both
primary table comparisons, as are unused-check-eval skipping and both heaps.
A second context adds only existing PVS/history/movetime-reserve features.

## Predeclared Gate

Use the unchanged frozen source reference
`8955614f62dc195717c0a65777f275bfa1a17e56` and the shared harness:

```powershell
.\scripts\verify-lazy-ordering.ps1 -ReferenceRoot ..\.coach3-reference\coach3 -OutputDirectory artifacts\throughput-cloud -Cloud -Experiment eval-tables -MeasureDepth 5 -WalkValidation
```

- Strict formatting/Clippy, full relevant release suites and all-feature
  compatibility. Keep root restrictions, terminal/draw/mate, interruption,
  history/TT and UCI lifecycle sentinels.
- 240 standard-corpus exact comparisons at depths 3/4/5, plus 256
  [seeded-walk comparisons](QUIESCENCE-BREADTH.md) at depths 4/5.
  Require equal depth, nodes, raw score, bestmove and legal PV.
- Instrumented/uninstrumented fingerprints and *all* operation counters match.
  Table arithmetic has no expected count reduction in the current counters.
  Do not weaken the gate to manufacture a work-saving claim.
- After all builds/tests finish: one excluded warmup and six serial measured
  rounds, alternating role order, on the fixed 20-position corpus at depth 5.
  These shared-runner timings are descriptive (`timingEligible=false`), not
  authoritative idle-machine speed or Elo evidence.
- Add per-position timing summaries: six-pair medians/ranges, faster repeats,
  sub-10 ms pair counts and each position's share of reference corpus time.
  Do not multiply this run's ratios by quiescence ratios from a different host.
- Reporting sentinels cover simple arithmetic, rounded-zero samples and
  incomplete sample rejection. A zero candidate time has no defined ratio;
  report it explicitly instead of dividing by zero or discarding a position.

This protocol changes validation/reporting only. Rust engine behavior, weights,
defaults, clock policy, dependencies and versions are unchanged. No matches,
local work or default promotion. One bounded standard runner, seven-day
report-only artifacts with executable files excluded.

## Next Decision

A neutral/slower feature stays off. A promising timing diagnostic earns an
incremental combination check against the already-verified quiescence filter,
not automatic promotion. Keep correctness, host-sensitive speed acceptance and
strength evidence distinct.

## Reporting Gate Repair

Source `45800ddb1856e74ae257833cebe294545320b5a8`, [run 49644615760](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49644615760),
passed all 496 exact comparisons, all release/compatibility tests and all
profile/counter gates, but failed the new position-summary sample/total guard.
No usable timing conclusion is recorded from the incomplete run.

The reporter now explicitly projects ordered round dictionaries to numeric
values before summation and uses named array arguments for indexed sample sets.
Guard errors retain actual count/total values. A cheap AST-extracted reporting
preflight tests the exact helper definitions, ordered-dictionary aggregation,
indexed six-sample binding, rounded-zero handling and invalid-sample rejection
before any engine build/search. It prints the old and explicit numeric totals
to establish the failure mechanism on the hosted PowerShell version.

Keep every engine gate, seed, feature setting and timing protocol unchanged.
Partial reports remain [artifact 16930341330](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49644615760/artifacts/16930341330)
until expiry; they are not a completed speed result. Rerun full validation.
