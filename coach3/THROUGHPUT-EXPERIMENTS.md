# Three Opt-In Throughput Experiments

Date: 2026-12-14. Requested after the static search audit.
These are not accepted speed gains, strength improvements or a release.
No version bump, commit, push, Coach 2.0 edit or Muse edit is part of this work.

## Isolation

Default Cargo features remain empty. Normal builds retain the cached-sort
candidate's behavior; these three new experiments require explicit features.
Existing `target/release/coach.exe` and `artifacts/binaries/` comparison engines
are not overwritten. Experimental binaries are saved in a fresh run directory.
Builds/tests use one job/thread and below-normal priority. Existing CMD matches
are not stopped, reconfigured or used as timing/strength evidence.

| Feature | Narrow change |
|---|---|
| `q-tactical-ordering` | Remove already-ignored quiet moves before non-check quiescence sorting |
| `q-check-eval` | Omit the unused in-check stand-pat evaluation, except at the ply cap |
| `eval-tables` | Use compile-time tables for the same fixed piece-square formulas |
| `throughput-experiments` | Enable the three features together |

The switches combine with the earlier `profile` and `reference-ordering`
development features. No new UCI options, pruning, depth limits, time policy,
evaluation weights, or dependencies are introduced.

## Preserved Behavior and Tests

Quiescence still generates all legal moves before terminal/draw tests. An
empty tactical subset is not treated as stalemate. Check evasions are never
filtered; promotions and legal en passant retain the original predicate.
Stable in-place move compaction adds no per-node heap allocation. Existing
sorting tie breaks preserve the order of the remaining moves.

The skipped static score was unused only for in-check, non-terminal nodes
below the maximum ply. The maximum-ply fallback still evaluates the position.
Mate continues to take precedence over the rule-50 draw check.

The table evaluator preserves material values, bishop pair, phase cap, color
orientation, integer arithmetic and final truncation. A frozen test-only
arithmetic oracle remains independent of table construction. Tests compare
all 768 piece/square/color entries, full evaluations on fixtures/seeded walks,
and promoted material that exceeds the phase cap.

Five new unit tests cover table/formula equivalence, stable tactical ordering
including en passant/promotions/check evasions, quiet-only versus stalemate
handling, mate/rule50 priority, and in-check maximum-ply behavior. With the
`profile` feature, the evasion test also checks the exact saved evaluation
count and confirms that the ply-cap evaluation is not omitted.

## Reproducible Correctness Matrix

```powershell
.\scripts\verify-throughput.ps1
```

This requires the preserved cached-ordering reference. It creates a new output
directory, builds portable release binaries with ordinary Cargo settings,
runs full default verification and combined release tests, and tests/lints
each independent feature as well as the combination. Every executable is
hashed and its feature set recorded. Environment/profile overrides are logged.
The script restores the caller's build environment and process priority.

It uses the UCI lab to compare the new default control against the preserved
cached-sort binary, then compares each of the three features and the combined
build against that control. Each comparison uses 20 fixtures at depth 3 and
requires equal depth, nodes, score, bestmove and legal PV. These are 100 paired
search comparisons, not 100 chess games. Failures/incomplete runs stay marked
as such; no timing or strength conclusion follows from a correctness pass.

One additional instrumented debug run compares operation counts with the saved
cached-sort profile. Only ordering-key and evaluation-call reductions are
expected; all other recorded search fingerprints/counters must remain equal.
Debug/profile elapsed times are explicitly ineligible as speed evidence.

Current run: `artifacts/throughput/three-experiments-20261214/`.
See its `status.txt`, individual logs, `binaries.json`, `manifest.json` and
`operation-summary.json` for actual completion/results, not assumed passes.

### Completed Results

- Full default release verification: 52 tests passed; formatting, strict Clippy,
  match-runner checks and 17 synthetic timing-report scenarios passed.
- Full combined release suite: 52 tests passed, none failed/ignored.
- Each of the three separate features and the combined feature: seven focused
  profile-enabled unit tests and strict all-target Clippy passed.
- All 100 paired UCI search comparisons passed with identical depth, nodes,
  score, bestmove and legal PV. No match games were launched.
- The diagnostic combined profile matches all other recorded counters and
  fingerprints against the saved cached-sort profile.

| Operation, 20 depth-3 fixtures | Cached-sort control | All three enabled |
|---|---:|---:|
| Ordering-key calculations | 2321914 | 315083 |
| Evaluation calls | 168633 | 148854 |
| Search node visits | 171312 | 171312 |

That is 86.4% fewer ordering keys and 11.7% fewer evaluation calls relative to
the already-cached sorter, not relative to the initial bootstrap. The table
lookup experiment changes work inside each evaluation, not the evaluation-call
count. No wall-time benefit, deeper-depth playing gain or Elo gain is established.
The three features remain disabled by default pending independent idle timing.

## Idle Timing Still Required

First finish the earlier cached-ordering timing gate. For independent timing
of these features once the machine is idle, use matching control/feature
builds from the recorded run, not an instrumented debug binary:

```powershell
$run = Join-Path $PWD 'artifacts\throughput\three-experiments-20261214'
$control = Join-Path $run 'binaries\coach-control.exe'
$lab = Join-Path $run 'binaries\coach-lab.exe'
foreach ($feature in @('q-tactical-ordering','q-check-eval','eval-tables','throughput-experiments')) {
    .\scripts\compare-search.ps1 -Reference $control `
        -Candidate (Join-Path $run "binaries\coach-$feature.exe") `
        -Lab $lab -Depth 4 -Repeats 6 -Timing -IdleConfirmed
}
```

Each run excludes a warmup and reports repeat/position variability. Do not
start these timed runs during existing matches. If one experiment is neutral
or slower, leave it disabled even if the combined build is faster. Follow
repeatable speed/correctness evidence with paired-opening smoke and broader
independent evidence before promotion. Fewer operations are not measured Elo.
