# Opt-In Principal Variation Search

Date: 2026-12-14. Feature: `pvs`. Disabled by default, and not included in
`throughput-experiments`. No commit, push, version change or release is implied.
Coach 2.0, Muse's files, active matches and saved executables remain untouched.

## One Search-Policy Experiment

The public search interface selects a compile-time implementation. Default
builds retain ordinary full-window alpha-beta. With `pvs`, the first searched
move at a node uses the current full window. Later moves in a wider-than-one
window receive a same-depth null-window probe. A probe that improves alpha
without reaching beta is re-searched at the same depth with the full window.
A cutoff already proven by the probe needs no additional full-window search.

There are no depth reductions, new evaluation terms, heuristic move exclusions,
aspiration windows, new time allocation rules or loosened TT history checks.
This is an original implementation of the algorithm, not copied engine code.
The earlier throughput features are independent and remain separately gated.

Important implementation boundaries:

- Root filtering happens before deciding whether this is the first searched
  move; excluded generated moves cannot cause the first legal choice to be
  searched with a narrow window.
- Existing TT bound classification uses the active search window. Mate-score
  normalization and history/rule50 qualification remain unchanged.
- The child repetition key is pushed once around both scout and re-search,
  and popped on either success or interruption. No early error propagation
  bypasses that cleanup.
- Only a completed root iteration replaces the returned move/score/PV and
  emits search information. Aborted probes/re-searches cannot publish bounds
  as completed exact results.
- Normal builds compile profiling increments out. Profile TSVs append scout,
  re-search, root-scout and root-re-search counters; existing named fields
  remain available.

## Correctness Gates

The test-only reference uses the same alpha-beta implementation with PVS
compiled off, avoiding a second independently drifting reference engine.
Its default build is also checked against the previously preserved binary.

Five PVS-specific unit tests cover 20 fixtures at depths 1, 2 and 3, additional
seeded positions, a later move that requires re-search, filtered root lists,
64 shallow node budgets plus recursive interruptions/recovery, and warm-hash
mate/rule50/repetition cases. Every selected move and PV must be legal. If a
bestmove changes, forcing it through the full-window reference must reproduce
the unrestricted reference score at the requested depth.

An integration sentinel covers both mate in two and the losing side's forced
reply. It requires the correct mate distance, no premature shallow mate score,
and a complete legal PV ending at checkmate. Existing UCI lifecycle, stop,
searchmoves, draw, evaluation symmetry and special-move gates also apply.

The UCI lab has a separate `compare-policy` mode. The original `compare` mode
still requires exact node/move/PV fingerprints; it is not weakened for PVS.
Policy mode requires identical completed depth and exact cp/mate score, checks
all PV moves legally, and independently forces every candidate bestmove
through a cold full-window reference. Node counts and tied PV/move choices
may differ. Missing/incomplete/failed runs are never accepted as complete.

Policy mode permits one pass and explicitly refuses timing eligibility. Its
wall-clock columns are diagnostics only; they are not performance evidence.
Tests check that tree changes cannot excuse score or depth differences and
that a reference client obeys/rejects legal/illegal root restrictions.

## Reproduction and Artifacts

```powershell
.\scripts\verify-pvs.ps1
```

The script runs full default verification, strict preservation of the earlier
default at depth 3, full PVS release tests/Clippy, policy comparisons at depths
3 and 4, and profile-enabled library compatibility checks with the earlier
throughput/reference-ordering switches. An instrumented debug suite must
match the uninstrumented PVS suite's nodes/scores/moves/PVs and exercise actual
scouts and re-searches. It does not run matches or accept timing evidence.

Current artifact directory: `artifacts/pvs/first-pvs-20261214/`.
Look at `status.txt`, per-stage logs, `manifest.json`, each `policy-dN/`'s
`searches.tsv`/`summary.txt`, and `pvs-profile-d3.tsv` for actual results.
The separate release executables are `binaries/coach-control.exe` and
`binaries/coach-pvs.exe`; previous binaries are not replaced. One build job,
one test thread and below-normal process priority limit local contention.
The caller's build settings/priority are restored after verification.

## Completed Results

- Final default verification and final PVS release suite each pass 60 tests,
  including the explicit mate-in-two/forced-loss horizon and complete-PV test.
- Default formatting, strict Clippy, UCI/process, dry-run match-runner and 17
  synthetic timing-report checks pass. PVS and compatibility Clippy pass too.
- The PVS/profile/throughput/reference-ordering combination passes 13 library
  tests, including both compile-time reference and PVS search implementations.
- The new default matches the preserved cached-sort executable's exact search
  fingerprint on all 20 depth-3 fixtures.
- All 40 external policy comparisons at depths 3/4 pass, including independently
  forced full-window reference verification of all 40 selected moves. Observed
  bestmoves and PVs also happen to match on these fixtures; this is not required
  for a legitimate equal-scoring tie.
- All 40 raw integer score comparisons pass before UCI mate-distance conversion.
  The instrumented debug PVS suite also matches the uninstrumented release
  PVS suite's complete node/score/move/PV fingerprints at depth 3.

| Requested depth | Reference nodes | PVS nodes | Fewer-node positions | More-node positions | Equal |
|---|---:|---:|---:|---:|---:|
| 3 | 171312 | 63928 | 9 | 8 | 3 |
| 4 | 559890 | 278340 | 15 | 3 | 2 |

Total node visits fall 62.7% at depth 3 and 50.3% at depth 4. Kiwipete is a
large contributor: excluding it, reductions are 8.6% and 28.0% respectively.
Depth-3 English increases from 4611 to 6014 nodes, so gains are not universal.
At depth 4, the three increases are pinned EP (845 to 863), mate-one (1310 to
1315) and pawn-race (453 to 456). No clock-speed/Elo inference follows.

The depth-3 counter run records 3235 scouts, 147 re-searches, 1287 root scouts,
39 root re-searches and 101 TT score cutoffs. These are diagnostic counters,
not elapsed-time savings. PVS remains disabled by default.

Final logs are `default-final-verify.log`, `pvs-final-release-tests.log` and
`final-status.txt`. They supersede the earlier full-test logs, which started
before the additional mate sentinel was written. The manifest records this
distinction and the final test source hash. Raw score tables are
`reference-raw-d3.tsv`, `reference-raw-d4.tsv`, `pvs-raw-d3.tsv` and
`pvs-raw-d4.tsv`. No games, timed acceptance or remote execution were run.

## Interpretation and Remaining Gates

Matching fixed-depth scores is a correctness gate, not a strength claim.
Reduced node visits are promising but not measured speed: PVS adds probes,
re-searches and branch overhead and can increase work when ordering is poor.
Report regressions per position as well as totals across independent sets.

After the existing matches finish, compare idle uninstrumented wall time
using score/optimal-move validation appropriate to different search trees.
Do not use the earlier exact-node timing summary by relaxing its checks.
Use paired-opening matches and broader evidence before enabling PVS by
default. Keep acceptance of PVS separate from the earlier throughput changes.

The subsequent [quiet-history experiment](QUIET-HISTORY-EXPERIMENT.md) is a
separate opt-in candidate, now correctness-verified with initial timing
evidence. It remains disabled by default. Its work does not update the frozen
PVS executables or measurements above; its own same-source controls, results
and remaining acceptance gates are recorded separately.
