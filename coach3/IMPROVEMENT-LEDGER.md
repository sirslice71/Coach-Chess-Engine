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

- Classification: one narrow operation-deferral hypothesis; verification pending.
- Rationale: the immediate heap prepares the next root even when the current
  selected move ends the node. The preceding profile counted 490321 and 455197
  unselected tail moves in the base/history corpora; these are opportunity
  indicators, not counts of repairs necessarily eliminated.
- Change: opt-in `lazy-deferred-repair`; delay repair until another request.
  Do not change key snapshots, ordering, evaluation, pruning or clocks.
- Required evidence: [deferred-repair gates](DEFERRED-REPAIR.md), including 320
  exact comparisons, all feature suites and no increased per-fixture heap work.
- Decision: pending. No promotion or match yet.
- Next decision: if deterministic work falls but timings remain neutral, compare
  a lighter first-pick/selection strategy or pivot to measured cache/search costs.
  Do not repeat the unchanged full-heap experiment or infer Elo from timings.

## Validation Backlog

Replace the recycled eight-opening policy with a reproducibly selected,
deduplicated set of genuinely different starts and an untouched holdout before
strength acceptance. Keep paired colors, binary hashes, fixed settings, legal
PGN/protocol validation and remaining-clock evidence separate from fixed-time
search quality. No tournaments are queued solely to fill the backlog.
