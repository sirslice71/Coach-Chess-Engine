# Unused In-Check Evaluation Cloud Gate

Status: passed; modest secondary opt-in candidate, not promoted.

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

## Completed Result

- Source `8bb23a4cf8f538b246ad221ecb5bf63d5bf359d3`; [run 49656200539](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49656200539) passed.
- 512 engine test executions, 12 reporting/context preflight cases, strict
  formatting/Clippy, all 496 exact comparisons and profile gates passed.
- Depth-5 evaluation calls fell from 2296027 to 2068210 (9.9222%) base and
  1145231 to 1041304 (9.0748%) with PVS/history/reserve. No fixture increased
  calls; every non-targeted counter and search fingerprint matched.
- Six measured serial alternating rounds after one warmup: median
  control/candidate ratio 1.014822 base (range 1.005321-1.022274) and
  1.023162 history (1.004047-1.057681), candidate faster6/6 each.
  Roughly 1.46% / 2.26% less corpus search time on this host, much smaller
  than the instrumented call-count reduction. No authoritative speed/Elo claim.
- All 11 base/nine history cases without short samples favored skipping.
  Median ratios favored 18/20 base, 15/20 history; three tiny history cases
  were slower, two tied. Short pairs remain 54/120 and 66/120.
  Kiwipete contributes 50.16% / 54.76% of reference time.
- Full derived [JSON evidence](evidence/q-check-eval-20261215.json) preserves
  operation counts, feature contexts, repeat totals and per-position summaries.
  Seven-day [artifact 16936727065](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49656200539/artifacts/16936727065)
  excludes executables.
- Decision: correct secondary opt-in candidate; modest hosted signal only.
  No default promotion or tournament. Next investigate legal-probe/deferred
  quiescence buffering rather than assuming more removed calls imply
  proportional speed. See [next probe plan](Q-LEGAL-PROBE-PLAN.md).
