# Evaluation Tables on a Quiescence-Filter Control

Status: passed; promising opt-in combination, not promoted.

## Question

The isolated sorting filter and isolated evaluation tables each passed
correctness gates and produced promising but host-specific timing diagnostics.
Their ratios came from different hosts/runs and must not be multiplied. Test
whether table arithmetic still helps after the quiescence sorting waste is
removed, using paired controls on the same hosted runner.

## Fixed Feature Contexts

| Role | Features |
|---|---|
| Control | `q-tactical-ordering` |
| Candidate | `q-tactical-ordering,eval-tables` |
| History control | `q-tactical-ordering,pvs,quiet-history,movetime-overhead` |
| History candidate | `q-tactical-ordering,pvs,quiet-history,movetime-overhead,eval-tables` |

Only table arithmetic differs within either pair. No heap, unused-check-eval
skip, new pruning, new evaluation weights or clock changes enter these primary
comparisons. The package's default features remain empty.

The shared harness now accepts explicit `-ControlFeatures`; initially only
empty or `q-tactical-ordering` are allowed. A nonempty control can test only
`eval-tables` or `q-check-eval`, preventing a redundant/bundled treatment.
Roles are named `control`/`history-control` rather than calling an opt-in
baseline `default`. The manifest records all four complete feature sets.

## Gates and Measurement

```powershell
.\scripts\verify-lazy-ordering.ps1 -ReferenceRoot ..\.coach3-reference\coach3 -OutputDirectory artifacts\throughput-cloud -Cloud -Experiment eval-tables -ControlFeatures q-tactical-ordering -MeasureDepth 5 -WalkValidation
```

- The frozen reference `8955614f62dc195717c0a65777f275bfa1a17e56` is built
  with the *same* respective control features, never compared across policies.
- Preserve 240 fixed-corpus comparisons at depths 3/4/5 and 256 seeded-walk
  comparisons at depths 4/5 (seed `20261215`), total 496. Require identical
  depth, nodes, raw scores, bestmoves and legal PVs.
- Require all operation counters and instrumented/uninstrumented fingerprints
  equal. Both controls already filter the same quiet moves; no new key-count
  saving is attributed to table lookups.
- Full control/candidate release suites, strict Clippy/format, compatibility
  and existing draw/mate/root/interruption/TT/history/lifecycle sentinels.
  Outer ordinary-default verification remains enabled separately.
- Reporting preflight now also verifies unflagged/stacked feature construction
  and rejects a redundant treatment before expensive engine work.
- All builds finish before one excluded warmup and six serial alternating
  measured repeats on the unchanged 20-position depth-5 corpus.
- Preserve per-position ranges, short-case counts and reference time shares.
  No walk-timing eligibility or statistically independent game claim.

This is an incremental check of an opt-in combination, not a default change.
Shared-runner diagnostics remain ineligible as authoritative hardware/Elo
acceptance. No match, release or local computer work is authorized by a ratio.
One bounded standard runner; seven-day report-only artifacts, no executables.

## Decision Policy

If incremental evidence is neutral or inconsistent, keep the combination off
and investigate rather than appeal to multiplied earlier ratios. If promising,
retain it as an opt-in candidate and separately test the remaining unused
in-check-evaluation path or a more directly evidenced bottleneck. Any eventual
promotion still requires explicit approval.

## Completed Result

- Source `be25c3f52ef2bd166760e640ada18bc71e0e49d2`; [run 49651422136](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49651422136) passed.
- 512 engine test executions, ten reporting/context preflight cases, strict
  lint/format, all 496 exact comparisons and every profile/counter gate passed.
- Six alternating measured depth-5 rounds after one excluded warmup:
  table-over-filter median control/candidate ratio 1.164616 base
  (range 1.143383-1.175644), 1.127553 history (1.114985-1.130207).
  Candidate faster 6/6 rounds in each; roughly 14.1% / 11.3% less corpus
  search time on this host. These are incremental, descriptive hosted results.
- Per-position median ratios favored tables in 18/20 base cases (two tied)
  and 19/20 history cases (one tied); no slower medians. Every non-short case
  favored the treatment (11 base/nine history). Short timing fluctuations
  remain noisy, not a playing-strength result.
- Kiwipete contributes 49.60% base / 54.89% history reference time. Short
  pairs remain 54/120 and 66/120; aggregate ratios are not equal-weighted breadth.
- Full derived [JSON evidence](evidence/q-tables-incremental-20261215.json)
  preserves repeats and per-position summaries. Seven-day report-only
  [artifact 16931759398](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49651422136/artifacts/16931759398)
  excludes executables. Do not multiply these ratios by isolated-run ratios.
- Decision: preserve the combination opt-in; no default, version, release,
  local engine or tournament changes. Next isolate the existing in-check
  unused-evaluation skip over this established control context, keeping the
  ply-cap evaluation and all quiet check evasions intact.
