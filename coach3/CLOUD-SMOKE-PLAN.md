# Bounded Cloud Smoke Plan

Status: completed successfully; candidate 14-11-7 (54.6875%), smoke only.

## Purpose and Engines

The [frozen-boundary gate](Q-PRODUCTION-BOUNDARY.md) passed 547 tests/992 exact
comparisons and supports a promising history-context probe candidate. A small
match can check legal play, process/clock stability and whether that throughput
signal survives a different evidence source. It cannot establish Elo.

Use same-source uninstrumented normalized builds already produced by the full
verification harness:

- Reference: `q-tactical-ordering,eval-tables,pvs,quiet-history,movetime-overhead`.
- Candidate: the same features plus `q-legal-probe`.
- Keep the small `q-check-eval` experiment out of both primary builds.
- Default engine settings/features/version do not change.

## Fixed Match Policy

- 16 distinct starts, one paired-color round per start: 32 games total.
- Seed `20261215`, deterministic shuffle covering all 16 exactly once.
- Fixed 0.200 s per move, Hash 32 MB, Threads 1, ponder off, concurrency 1.
- Maximum 100 full moves per game, then an explicitly reported length draw.
- Predeclare 20 ms manager tolerance, not the old local script's 100 ms.
  Do not increase it after forfeits or hide clock failures as normal games.
- Capture manager debug protocol with receipt timestamps. Independently check
  commands, legal positions/replies and move durations; receipt times are not
  engine CPU measurements or general real-time guarantees.
- EPD setup preserves board/turn/castling/legal EP; counters/history reset
  equally for both colors. Record this limitation and the exact EPD/hash.
- One standard hosted job, bounded at 60 minutes to include the full correctness
  pipeline plus this finite match. This is a job-runtime bound, not an increased
  engine clock tolerance. No parallel matches or paid/larger runners.
- Any crash, disconnect, forfeit, illegal move, incomplete output or unexpected
  option/warning must be diagnosed. No seed reroll, margin bump or retry until
  a better score appears. A completed low score remains evidence.
- Use 7-day PGN/protocol/config/validation reports only; exclude tool archives,
  extracted executables, engine binaries and staged source.

## Predeclared Starts

These hand-authored public opening sequences are fixed before candidate
searches. They are not chosen by eval or match outcome, not claimed balanced
by an oracle, and not statistically independent samples of all chess.
Implement an explicit `smoke16` policy without changing legacy-eight defaults.
Require legal replay, 16 unique canonical starts, no overlap with the old eight,
and refusal to recycle this policy when requested pairs exceed 16. A typo may
be corrected only from a legality failure, never from a score.

| ID | UCI Moves |
|---|---|
| italian-two-knights | `e2e4 e7e5 g1f3 b8c6 f1c4 g8f6 d2d3 f8c5 e1g1 d7d6 c2c3 e8g8` |
| ruy-quiet | `e2e4 e7e5 g1f3 b8c6 f1b5 g8f6 e1g1 f8c5 d2d3 d7d6 b1c3 e8g8` |
| scotch-exchange | `e2e4 e7e5 g1f3 b8c6 d2d4 e5d4 f3d4 g8f6 b1c3 f8b4 d4c6 b7c6` |
| petrov-center | `e2e4 e7e5 g1f3 g8f6 f3e5 d7d6 e5f3 f6e4 d2d4 d6d5 f1d3 b8c6` |
| sicilian-closed | `e2e4 c7c5 b1c3 b8c6 g2g3 g7g6 f1g2 f8g7 d2d3 d7d6 g1e2 g8f6` |
| sicilian-open | `e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6 f1e2 e7e5` |
| french-advance | `e2e4 e7e6 d2d4 d7d5 e4e5 c7c5 c2c3 b8c6 g1f3 d8b6 f1d3 c8d7` |
| french-exchange | `e2e4 e7e6 d2d4 d7d5 e4d5 e6d5 g1f3 g8f6 f1d3 f8d6 e1g1 e8g8` |
| caro-advance | `e2e4 c7c6 d2d4 d7d5 e4e5 c8f5 g1f3 e7e6 f1e2 g8e7 e1g1 c6c5` |
| scandinavian | `e2e4 d7d5 e4d5 d8d5 b1c3 d5a5 d2d4 c7c6 g1f3 c8f5 f1c4 e7e6` |
| queens-gambit-exchange | `d2d4 d7d5 c2c4 e7e6 b1c3 g8f6 c4d5 e6d5 c1g5 f8e7 e2e3 e8g8` |
| slav-exchange | `d2d4 d7d5 c2c4 c7c6 c4d5 c6d5 b1c3 g8f6 g1f3 b8c6 c1f4 c8f5` |
| kings-indian | `d2d4 g8f6 c2c4 g7g6 b1c3 f8g7 e2e4 d7d6 g1f3 e8g8 f1e2 e7e5` |
| grunfeld-exchange | `d2d4 g8f6 c2c4 g7g6 b1c3 d7d5 c4d5 f6d5 e2e4 d5c3 b2c3 f8g7` |
| english-symmetrical | `c2c4 c7c5 g1f3 g8f6 b1c3 b8c6 g2g3 g7g6 f1g2 f8g7 e1g1 e8g8` |
| reti-center | `g1f3 d7d5 g2g3 g8f6 f1g2 e7e6 e1g1 f8e7 d2d4 e8g8 c2c4 c7c6` |

## Cloud Tool Provenance

Use official [CuteChess v1.5.1](https://github.com/cutechess/cutechess/releases/tag/v1.5.1),
asset `cutechess-1.5.1-win64.zip`, GitHub asset ID `447299570`, size
37987786 bytes. Verify the published SHA256 before extraction/execution:

`048942ca3473db860cb914fe94108da37051f693f47e368688ec6ec450f924bc`

Pin the Python validator to `chess==1.11.2` and Python 3.12, not a floating
latest package. The [official tagged package](https://github.com/niklasf/python-chess/tree/v1.11.2)
declares name `chess`, version 1.11.2, and Python >=3.8. Verify the runtime
version. Use its PGN/SAN/board legality implementation rather than hand-rolling
chess rules.

CuteChess and python-chess are GPLv3-family external test tools
([CuteChess license](https://github.com/cutechess/cutechess/blob/v1.5.1/COPYING),
[python-chess license](https://github.com/niklasf/python-chess/blob/v1.11.2/LICENSE.txt)).
Do not copy their implementations into Coach or redistribute their binaries.
The Rust engine retains its existing code/dependency licensing.

## Independent Validation

Require 32 complete legal PGNs, 16 exact paired starts with swapped engine
colors, no parser errors and no missing/duplicate games. Score explicitly
from the candidate perspective, with named win/loss/draw fields.

Validate UCI position histories and bestmove legality separately from the
PGN parser, pair each response with its go command, and compare the chronological
responses with PGN moves. Reject pending/unsolicited replies, unexpected ponder,
incorrect movetime or failed positions. Preserve depth/nodes/eval/time observations
for later mining, not as a substitute for an actual game score.

A successful smoke is not default promotion or proof of strength. If the
clock/legality gates fail, keep the candidate off and diagnose first. If the
score is neutral/negative, record it without launching a longer favorable-seed
match. If promising, choose the next independent evidence policy explicitly.

## Implementation

`coach-lab openings --policy smoke16` enforces non-recycling; legacy remains the
CLI default. `scripts/run-cloud-smoke.ps1` checks the current full-verification
manifest and binary/source hashes before fetching the pinned manager. It uses
only the verified history-control/history-candidate binaries. The runner records
complete debug JSONL while suppressing wire chatter in the job console.

`validate_cloud_smoke.py` independently replays positions, PVs and PGNs using the
pinned external rules library, pairs every move with its command, rejects clock
and protocol failures, and reports candidate W/L/D plus depth/time observations.
Synthetic tests include tampered settings/openings, illegal/null replies/PVs,
missing/unsolicited replies, wrong colors, non-natural results and overruns.
The legacy dry-run tests also check the new policy without launching games.

## Completed Result (2026-12-15)

Source `eab389dd47082dbcc8c6b434115ae3adaf23a4ec`; [run 49710474278](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49710474278).
561 engine test executions, 15 independent-validator tests and 992 exact
comparisons passed, with strict gates and frozen-source guard intact.

Candidate **14 wins, 11 losses, 7 draws**, 17.5/32 (54.6875%). The 16 paired
totals favored candidate in four pairs, reference in three, with nine tied.
White scored 70.3% across both engines; pairing mitigates but does not erase
opening-policy limitations. One game was explicitly capped by length.

Independent validation passed all 3444 legal protocol/PGN moves and legal
reported PVs. Both roles supplied 1722 replies, median completed depth 7.
Maximum native go/reply durations were 176 ms reference / 177 ms candidate;
maximum reported completed-iteration time 175 ms each. No forfeits, illegal
moves, missing replies, clock failures or unexpected engine warnings. This
demonstrates this finite run, not a hard real-time guarantee.

Same-source history probe timing ratio 1.082194, pinned history 1.096073,
faster6/6 rounds. Base gains remained small/mixed; disabled-default medians
0.995212/0.997382 had ranges crossing one, as did rebuild controls. Preserve
all eight contexts in [derived evidence](evidence/q-probe-smoke-20261215.json);
do not use the smoke score to waive timing/default uncertainties or infer Elo.

Initial attempts failed before games: rustfmt, then expected-negative native
exit-code leakage in the test harness. Both were repaired without changing
engine behavior, starts or clock tolerance. The completed result was the only
game run; no favorable-seed retry occurred.

Keep everything opt-in. Next inspect TT probe/rejection denominators and
potential avoidable generation before considering another search improvement;
do not repeat this identical smoke as independent strength confirmation.
