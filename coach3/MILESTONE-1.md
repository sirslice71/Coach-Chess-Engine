# First Search-Speed Candidate and Reproducible Lab

## Status and Isolation

- Original bootstrap preserved in local commit `dde6c49` on `codex/bootstrap`.
- Original executable copied to `artifacts/binaries/coach-bootstrap.exe`:
  SHA256 `28EFAF46427635BC80337AF8B4460DD75F4D647750E7E37ADC90644738912F1A`.
- No remote, push, version promotion, Coach 2.0 edits, or Muse edits.
- New builds use separate `artifacts/target/` directories. The original
  `target/release/coach.exe` is not overwritten during this milestone.
- Existing CMD matches are not stopped, reconfigured, or joined. Build jobs
  and tests run serially at below-normal priority. Some resource contention
  remains possible, so agent-run timed performance/strength runs were deferred.
  The later user-run, declared-idle timing result is recorded below.

The candidate, lab tooling and documentation changes after the bootstrap
commit remain local and uncommitted. This is not a strength acceptance.

## One Narrow Engine Change

The bootstrap sorted moves with a key function that repeatedly queried the
board during comparisons. The candidate computes the same complete key once
per move into a fixed-size stack buffer, sorts cached keys, and copies the
same order back. No per-node heap allocation is introduced. Integer tie breaks
retain the original total order, including promotions and the TT move.

No evaluation constants, pruning, reduction, draw policy, time management,
search depth or root filter behavior is intentionally changed.

The 20-position depth-3 instrumented comparison recorded:

| Counter | Original sorter | Cached sorter |
|---|---:|---:|
| Search nodes | 171312 | 171312 |
| Move-generation calls | 171332 | 171332 |
| Static evaluation calls | 168633 | 168633 |
| Ordering calls | 91743 | 91743 |
| Ordering-key computations | 22498426 | 2321914 |

All 20 depth/node/score/bestmove/PV fingerprints and non-key operation
counters match. This is about **89.7% fewer key computations**, not an 89.7%
search-speed improvement. At this counter-only stage, wall-clock benefit was
not established. Timings collected while other matches run are not acceptance
evidence; the subsequent declared-idle result is recorded below.

Artifacts: `artifacts/profile-baseline-d3.tsv` and
`artifacts/profile-candidate-d3.tsv`. `scripts/compare-profiles.ps1` checks
every non-timing fingerprint/counter before reporting key-work reduction.

## Opt-In Profiling and Broader Fixtures

The `profile` Cargo feature enables component calls/timers for move generation,
evaluation, ordering, qsearch and TT use. Normal builds have those hot-path
counter/timer statements compiled out. Instrumented timings are diagnostic,
not valid substitutes for uninstrumented A/B runs.

The `reference-ordering` feature restores the uncached sorter for repeatable
development comparisons; do not accidentally use it as the optimized build.
Default features use cached ordering. Both use the same scoring/tie-break key.

The suite includes eight public opening lines and twelve explicit fixtures:
startpos, kiwipete, rook ending, pawn race, promotion, legal/pinned EP,
castling, mate, rule-50, and twofold/threefold history. It uses no held-out
Coach tuning set. This is wider coverage, not exhaustive chess correctness.

Commands after building the corresponding variants:

```powershell
.\artifacts\binaries\coach-profile-candidate.exe profile 3
.\scripts\compare-profiles.ps1 `
    -Reference artifacts\profile-baseline-d3.tsv `
    -Candidate artifacts\profile-candidate-d3.tsv
```

## Controlled Search Comparison

`coach-lab` drives two native UCI engines, with one search at a time, cold Hash
32 MB per fixture, Threads=1, fixed depth and alternating engine order. It
checks exact completed depth, nodes, cp/mate score, bestmove and legal PV.
Incomplete/bound-only answers do not count as exact scores. Output directories
must be new; a failed/incomplete run cannot silently replace an earlier result.
Its Windows child engines are hidden and below-normal priority. Cleanup targets
only the child processes it owns, never a global process name or running match.

Short correctness-only comparison, safe to defer too if the machine is busy:

```powershell
.\scripts\compare-search.ps1 -Depth 3
```

Default paths use the preserved bootstrap and isolated ordering candidate.
The wrapper records executable hashes and labels ordinary runs timing-ineligible.
This controlled comparator requires native engines advertising Hash and Threads;
it is not a universal client for old launchers or arbitrary third-party engines.

When the machine is idle, run **uninstrumented** binaries:

```powershell
.\scripts\compare-search.ps1 -Depth 4 -Repeats 6 -Timing -IdleConfirmed
```

This adds one warmup repeat, excludes it from timing summaries, and alternates
engine order across positions/repeats. Wall timings include UCI request/response
overhead, unlike the internal component timers. Equal search fingerprints are
mandatory before interpreting timing. Report per-repeat ratios and variability;
do not infer Elo or universal speed from this fixed corpus.

### Timing Report Validation

The timing wrapper now writes `timing-summary.json` automatically, alongside
the existing per-repeat file. `scripts/summarize-timing.ps1 -RunDirectory PATH`
can regenerate a report object from saved artifacts without launching engines.

It requires timing-eligible metadata and matching completed lab status/config,
one excluded warmup, at least three measured repeats, distinct executable
hashes, exactly 20 paired fixture samples per repeat, positive finite elapsed
times, and unchanged depth/nodes/score/bestmove/PV across roles and repeats.
Incomplete runs, duplicate/missing samples and recorded differences are errors.
Our earlier correctness-only run is deliberately rejected as timing evidence.

The report includes median/min/max corpus time ratios, each position's median
and range, faster/slower position counts, warnings when repeats disagree, and
warnings for measured pairs containing a search shorter than 10 ms. A ratio
above 1 means the candidate finished faster. Time reduction is `1 - 1/ratio`,
not `ratio - 1`. These are descriptive measurements, not confidence intervals,
automatic promotion, strength evidence or a substitute for independent runs.
Recorded flags cannot independently prove an idle machine or uninstrumented
binaries; both remain prerequisites for interpreting a real timing run.

`scripts/test-timing-report.ps1` passes 17 synthetic scenarios under both
Windows PowerShell 5.1 and PowerShell 7. They validate warmup exclusion,
arithmetic, mixed results, individual position regressions and malformed-run
rejection. Synthetic timing numbers are never Coach performance results.
The standard verification script now includes these report tests. No engine
code, saved candidate executable, or live match is changed by this tooling.
The full gate passes 47 Rust tests, strict Clippy, formatting, match-runner
checks and all 17 report scenarios; log: `artifacts/verify-timing-tooling.log`.

## Paired-Opening CuteChess Runner

Uses the installed CuteChess CLI rather than implementing chess adjudication
again. Its options were checked against that installation's `-help` output.
It runs only Coach 3 baseline versus candidate by default; its Hash/Threads
options must not be blindly applied to ShallowBlue or engines lacking them.

```powershell
.\scripts\match.ps1 -Pairs 10 -SecondsPerMove 3
```

This is a **dry run**. It generates a seed-shuffled EPD pair plan, records
both engine hashes, opening hash, complete argv, seed, thread/hash/time/margin
settings, and absolute PGN/log paths. It launches no engines or games.

Only after the current matches finish and the machine is idle:

```powershell
.\scripts\match.ps1 -Pairs 10 -SecondsPerMove 3 -Run -IdleConfirmed
```

Policy: concurrency 1, one thread each, no pondering, fixed movetime, 100 ms
equal transport margin, each opening twice with colors swapped. The eight
opening positions are shuffled once per seed and cycled only after coverage.
EPD uses position-only starts, resetting counters/prior history; comparison
history fixtures separately test game-history handling. Max-moves adjudication
is disabled by default; a requested `-MaxMoves` is recorded explicitly.

The wrapper creates the output directory before CuteChess runs, uses `-pgnout`
and `st` without conflicting `tc`, and refuses to reuse a directory. Run completion
requires the expected finished PGN game count and matching starts/swapped colors
in every adjacent pair. Results use explicit candidate wins/losses/draws/points.
The summary reads controlled PGN headers; CuteChess, not this header reader,
validates gameplay. An interrupted or malformed match is not accepted as complete.

Dry-run tests use a deliberately non-executable CuteChess placeholder, proving
that preparation does not launch it. Synthetic PGN header fixtures exercise
summary logic and are never reported as actual match evidence. No tournament
or strength result is claimed for this milestone while existing matches run.

## Additional Correctness Coverage While Matches Run

`tests/invariants.rs` adds five test-only regression checks. The targeted
release-mode run passes all five, and the complete `scripts/verify.ps1` gate
passes all 47 tests, strict Clippy, formatting and dry-run harness checks.
Targeted execution takes under a second, but that is test bookkeeping, not
search-speed evidence. Builds/tests use the isolated
artifact target, one build job and one test thread at below-normal priority.

- All 20 fixtures preserve legal move sets, evaluation and depth-2 perft counts
  after rank reflection plus color/turn exchange. The transform is involutive.
- Six fixed seeds exercise up to 64 legal plies each, checking unique move
  generation, UCI round trips, king/color bitboards, FEN/hash reconstruction,
  and complete board/repetition-history restoration when undoing the walk.
- Rejected malformed/illegal moves leave both board and threefold history
  unchanged; a subsequent real undo still removes the expected occurrence.
- Black-side castling, capture-underpromotion and en passant restore full
  state on undo. Capturing a castling rook removes its castling right.
- Twelve opening/diagnostic positions have matching depth-2 scores when a
  single allowed root move is color-flipped; PVs stay legal and inputs intact.
  Both inputs intentionally use fresh FEN-only history for this symmetry test.

No production engine code or saved comparison binaries change in this pass.
Targeted log: `artifacts/verify-invariants.log`. Full verification log:
`artifacts/verify-invariants-full.log`.

## Remaining Gates

The next independent throughput hypotheses and their acceptance gates are in
[SEARCH-AUDIT.md](SEARCH-AUDIT.md). That audit uses saved counters and source;
it is not another engine patch or a new speed result.
The three subsequently requested opt-in implementations are documented in
[THROUGHPUT-EXPERIMENTS.md](THROUGHPUT-EXPERIMENTS.md), separately from this
cached-ordering milestone's acceptance decision.

Completed: the expanded portable suite passes **47 tests**, strict Clippy passes,
all 20 uninstrumented candidate/committed-bootstrap fingerprints match, and
the match-runner dry-run/metadata/summary rejection checks pass. No tournament
has been run. Earlier counter-profile/busy-machine search timings remain
ineligible; the later user-run idle comparison is distinguished below.

Logs: `artifacts/verify-ordering.log`, `artifacts/clippy-ordering.log`, and
`artifacts/compare/ordering-v-bootstrap-d3/` (status PASS, timing_eligible=false).
The move-order unit test compares against the original comparator on more than
500 legal-walk/TT-move cases, independent of the broader UCI fingerprint gate.

Optional feature library tests pass for both `profile` and
`profile,reference-ordering` (two tests each). Strict Clippy also passes with
`profile,reference-ordering`, and with all features using `-C target-cpu=native`.
The PEXT dependency intentionally rejects portable all-feature builds without
BMI2 enabled; this is not an engine test failure. The native feature check is
local-only, not a portable release build. Logs are in
`artifacts/verify-profile-unit.log`, `artifacts/verify-reference-ordering-unit.log`,
`artifacts/clippy-reference-features.log` and
`artifacts/clippy-all-features-native.log`. All PowerShell scripts parse, and
dry-run tests reject incomplete games, wrong color pairing and mismatched FENs.

1. Extend the initial idle timing evidence with an independent/deeper run as
   needed, and measure the newer opt-in throughput changes separately.
2. Run a paired-opening smoke, followed by broader independent evidence.

Do not promote the candidate merely because key work falls or a 20-game match
scores well. Keep timing, correctness and strength evidence separate.

## 2026-12-14 - First Declared-Idle Cached-Sorter Timing

- Status: measured corpus speed improvement; not strength/release acceptance.
- Commit: uncommitted experiment after bootstrap `dde6c49`; no new commit/push.
- Run: `artifacts/compare/20261214-204524-4198527/`.
- Reference: `coach-bootstrap.exe`, SHA256
  `28EFAF46427635BC80337AF8B4460DD75F4D647750E7E37ADC90644738912F1A`.
- Candidate: `coach-ordering-candidate.exe`, SHA256
  `57F9342FE97A0EF18207EBAB267A04761EBBAD805D5C9F9F7EB17A21BF96EED4`.
- Settings: uninstrumented preserved binaries, depth 4, Hash 32 MB, Threads 1,
  one concurrent search, alternating role order, one warmup plus six measured
  repeats of 20 fixtures. The user supplied `-Timing -IdleConfirmed`; actual
  background idleness is declared rather than independently monitored.
- Identity: all 140 paired search comparisons match depth, nodes, exact score,
  bestmove and legal PV. These are searches, not 140 chess games. Warmup is
  excluded from timing, leaving 120 measured pairs.
- Median corpus ratio: 1.677147x, or 40.374949% less elapsed time for the same
  search work. All six measured repeats favor the candidate; ratios range
  from 1.669489x to 1.689161x. This includes UCI transport overhead.
- Position medians: 15 faster, 5 slower. Slower IDs are legal-ep, mate-one,
  pawn-race, pinned-ep and rule50. All five have sub-millisecond median searches
  (roughly 0.2-0.7 ms). Their paired ratios are noise-sensitive; do not declare
  a meaningful regression or dismiss a real fixed overhead without longer
  measurement. The report flags 70 measured pairs with a search below 10 ms.
- Excluding Kiwipete, per-repeat corpus ratios still range from 1.665941x to
  1.701172x, so the aggregate win is not confined to that large fixture.
- Validation: `scripts/summarize-timing.ps1` rechecked the saved metadata,
  hashes/status, sample pairing, warmup exclusion and search fingerprints.
- Decision: the cached sorter now has repeatable same-work timing evidence on
  this suite. No Elo, universal speed, deeper-depth strength or release claim.
  This run does not test the three opt-in throughput features or PVS, and
  their proposed gains must not be multiplied together without measurement.
- Next: separate timing of the throughput features, independent/deeper corpus
  confirmation, then paired-opening smoke. PVS needs its own score/optimal-move
  gate because its node counts intentionally differ.
