# Unused In-Check Evaluation Cloud Gate

Status: prepared; no result assumed.

## Isolated Hypothesis

The existing opt-in `q-check-eval` flag omits a static evaluation only when
quiescence is in check and the maximum-ply fallback is not about to use it.
The original search sets best to negative infinity and searches every legal
evasion on this path. The skipped stand-pat score is otherwise unused.

The compiler may already remove some uninstrumented work. A profile call-count
saving alone does not establish speed. Full quiet evasions, mate-before-draw
priority and maximum-ply static evaluation are mandatory invariants.

## Fixed Contexts

| Role | Features |
|---|---|
| Control | `q-tactical-ordering,eval-tables` |
| Candidate | `q-tactical-ordering,eval-tables,q-check-eval` |
| History control | `q-tactical-ordering,eval-tables,pvs,quiet-history,movetime-overhead` |
| History candidate | `q-tactical-ordering,eval-tables,pvs,quiet-history,movetime-overhead,q-check-eval` |

Filter and tables have prior independent and incremental evidence. This test
adds only unused-check-eval skipping; no heap, new pruning, weights or clocks.
Feature construction is explicit and preflight-tested; duplicate table
treatments over this control are rejected. Defaults remain empty.

## Predeclared Gates

```powershell
.\scripts\verify-lazy-ordering.ps1 -ReferenceRoot ..\.coach3-reference\coach3 -OutputDirectory artifacts\throughput-cloud -Cloud -Experiment q-check-eval -ControlFeatures 'q-tactical-ordering,eval-tables' -MeasureDepth 5 -WalkValidation
```

- Frozen source `8955614f62dc195717c0a65777f275bfa1a17e56` uses identical
  control features for preservation pairs. No cross-policy comparison.
- Keep ordinary-default verification, all relevant control/candidate release
  suites, strict formatting/Clippy, compatibility and lifecycle/root/draw/mate/
  interruption/TT/history sentinels. The existing in-check ply-cap test checks
  both the exact skipped-call count and retained maximum-ply evaluation.
- 496 exact external comparisons: 240 fixed corpus at depths 3/4/5 plus 256
  seeded-walk comparisons at depths 4/5, unchanged seed `20261215`.
- Require equal depth/nodes/raw scores/bestmoves/legal PVs and instrumented/
  uninstrumented fingerprints. Only `eval_calls` may decrease; no per-fixture
  increase and a strict aggregate reduction in both contexts. Every other
  operation counter must match.
- After builds/tests: fixed depth 5, one excluded warmup, six serial measured
  rounds with alternating role order, per-position distributions/time shares
  and short-case counts. Shared-runner diagnostics, not authoritative speed,
  Elo or a match result. Do not multiply earlier hosted ratios.
- One bounded standard runner, seven-day report-only artifacts, no executable
  uploads, local work or tournaments.

This changes validation context only, not Rust engine code, dependencies,
versions, defaults or time policy. A neutral/slow result stays off even if
instrumented call counts drop. A promising result earns further verification,
never automatic default promotion.
