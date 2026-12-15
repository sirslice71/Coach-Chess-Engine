# First Smoke Match Deadline Audit

Date: 2026-12-15. Status: **forfeit confirmed; cause not reproduced**.
No engine source, time policy, frozen binary or original match was changed.

## Evidence

Match: `artifacts/matches/20261215-070006-7778346/`.
Candidate PVS+history scored 9-6-5 (57.5%) against PVS-only, including a
time loss in game 7. Both roles used fixed one-second searches with a 100 ms
CuteChess margin. The PGN legally replays to this Black-to-move position:

```text
8/8/2k5/1b6/1P6/4B3/1K6/6q1 b - - 0 56
```

The last move was 56.Bxe3. Rounded PGN elapsed annotations are insufficient
to reconstruct the missing reply's precise elapsed time or establish cause.

## Bounded Replay

Tool: `tools/audit-deadlines.py`, using the existing python-chess installation
as an analysis-only dependency. It checks the played executable hashes,
preserves legal move history in UCI position commands, alternates role order,
validates replies and shuts down only subprocesses it owns.

Output: `artifacts/deadline-audit/match-game7-original/` contains the position,
individual timings, last completed search info, stderr logs and summary.

Each role received six cold probes, four probes preceded by a previous-turn
search to approximate retained TT state, and two cold probes with Move
Overhead increased from 25 to 150 ms. All requested 1000 ms.

| Role | Cold range, ms | Warm-prefix range, ms | Overhead 150 range, ms |
|---|---|---|---|
| PVS control | 1000.265-1000.530 | 1000.401-1000.583 | 1000.477-1000.514 |
| PVS+history | 1000.283-1000.577 | 1000.299-1000.696 | 1000.494-1000.503 |

All 24 target replies were legal and below 1100 ms. There were eight additional
prefix searches. Engines' stderr logs were empty. These are host-observed
stdin-to-stdout times, including reader scheduling, not precise CPU times.
The prefix is not an exact reconstruction of TT state after the entire game.
Failure to reproduce does not clear the forfeit or establish GUI/OS fault.

## Shared Timing Observation

`src/uci.rs::parse_go` sets a fixed movetime hard limit to the full requested
duration, without subtracting Move Overhead. Remaining-clock allocation does
reserve overhead. The overhead probes agree with that fixed-time behavior.
`src/search.rs` checks its hard clock at the first node and every 1024 nodes.
These policies are shared by both played binaries, not introduced by history.
Neither observation alone explains a reply exceeding the match allowance.

## Next Gate

Keep history disabled by default and preserve this result, including the loss.
Test any fixed-movetime safety reserve as a separate, explicit experiment
applied equally to control and candidate. Use timestamped UCI transcripts on
the next match so another missing/late reply can be diagnosed directly.
Do not silently increase the tournament allowance, discard the loss or claim
the issue is fixed on the strength of these replays.

To repeat the bounded audit, use a new output directory and a Python environment
with python-chess installed:

```powershell
python -B tools/audit-deadlines.py --run artifacts/matches/20261215-070006-7778346 --output artifacts/deadline-audit/new-run
```

No long match, default promotion, version bump, commit or push is part of
this audit.

## Verification

`scripts/verify.ps1` passes after the audit additions: 67 Rust tests, formatting,
strict Clippy, match-runner checks and all 17 synthetic timing-report scenarios.
Log: `artifacts/verify-deadline-audit.log`. Builds used a separate
`target/deadline-audit-verify/` directory. The original default executable and
both played match executables retain their previously recorded SHA-256 hashes.

## Opt-In Reserve Experiment (2026-12-15)

Feature: `movetime-overhead`, disabled by default. Fixed movetime alone uses
`requested.saturating_sub(overhead)` milliseconds as its hard search budget.
An exhausted budget returns a legal fallback. Zero overhead preserves the
full request. Remaining-clock allocation, infinite searches, node/depth limits,
search ordering, evaluation and the clock-polling interval are unchanged.
This is a transport reserve, not proof of the earlier forfeit's cause or cure.

Run: `artifacts/movetime-overhead/20261215-075100-1326093/`.
Reproduce verification with `scripts/verify-movetime-overhead.ps1 -IdleConfirmed`.
The default and two experimental roles each pass 69 tests, plus strict Clippy.
The combined compatibility library passes 20 tests. There are 100 exact UCI
fingerprint comparisons: 20 default-preservation cases, and each experimental
role against its own saved counterpart at depths 3/4 (20 cases per depth).
Depths, nodes, scores, bestmoves and legal PVs are unchanged. Both roles use
the reserve: PVS+reserve control versus PVS+history+reserve candidate. The
separate throughput flags are not bundled in. Original binaries are preserved.

All builds finished before serial timing probes began. At the flagged position,
28 target probes plus eight warm-prefix searches completed with legal replies.
Both roles responded around 1000 ms with zero overhead, 975 ms with the default
25 ms overhead, and 850 ms with 150 ms overhead. The largest default-overhead
target response was 975.746 ms; none exceeded the 1100 ms match allowance.
These short host-observed probes demonstrate the configured reserve, not
full-game reliability or a guarantee under scheduling stalls.

`scripts/match.ps1 -DebugProtocol` now saves raw CuteChess debug output in
`match.log`, plus JSONL receipt timestamps in `protocol.jsonl`. Native CuteChess
timestamps are retained inside each line. Receipt timing can be distorted by
pipe buffering/scheduling; it is not engine-side time. Logging is opt-in and
adds observer overhead. This uses `-debug all` because this installed CuteChess
1.5.1 rejects bare `-debug`, consistent with its reported issue:
<https://github.com/cutechess/cutechess/issues/882>.
Coach accepts `debug on` as a no-op; the command does not change search policy.

Two attempts using bare `-debug` failed before any games launched; those logs
are preserved in `logging-check/` and `logging-check-b/`. The corrected
`logging-check-c/` completed two games capped at one full move, validating
paired PGNs, four go/bestmove exchanges and monotonic receipt stamps. Its two
forced short draws are **harness checks only**, not strength or reliability
evidence. Synthetic harness tests cover the explicit debug argument as well.

Next: a 50-game, 1 s/move paired match with the reserve enabled equally and
protocol logging active. Keep the 100 ms tournament allowance unchanged.
The current opening plan cycles eight FENs, so this larger run checks practical
clock reliability but does not provide 25 independent opening pairs. Broader
opening evidence is still needed before strength acceptance. No default
promotion, commit, push or version change is included.

## Completed Fifty-Game Follow-Up

Run: `artifacts/matches/20261215-080853-5798810/`. Candidate 23-17-10 (56%).
All 50 games completed without reported time forfeits/crashes. The saved binary
hashes match the intended safety-adjusted builds. A legal PGN replay and full
protocol audit match all 5998 moves, side/player identities and game results.

| Role | Replies | Median / p99, ms | Maximum, ms | Above 1000 ms | Above 1100 ms |
|---|---:|---|---:|---:|---:|
| PVS+reserve control | 2997 | 975 / 978 | 1017 | 2 | 0 |
| PVS+history+reserve | 3001 | 975 / 978 | 1043 | 1 | 0 |

These are native CuteChess go-send/bestmove-receive durations, not engine CPU
time or buffered host receipt deltas. The p99 values use nearest rank. The
occasional overrun of the nominal 1000 ms shows why a clean match must not be
described as a hard real-time guarantee. The original loss remains unexplained.

The final diagnostic is `protocol-audit-v2/` inside that run. The earlier
`protocol-audit/` output is retained; it counted PGN Termination tags, which
are absent here. V2 additionally records the explicit protocol ending reasons:
40 mates and 10 ordinary draws, matching the reported tournament summary.

Reusable analysis tool: `tools/summarize-match-protocol.py`. It checks paired
legal PGNs, binary identities, every request/reply, complete serial game order,
game results and monotonic host receipt stamps, without launching engines.
`tools/test_match_protocol.py` exercises valid and rejected synthetic transcripts.
Both use the analysis-only python-chess dependency, not an engine dependency.
All seven synthetic audit tests pass. Post-audit `scripts/verify.ps1` also
passes: 69 Rust tests, formatting, strict Clippy, harness checks and 17 timing
report scenarios. The verification log is in `protocol-audit-v2/verify.log`.
No engine source, frozen executable, default feature or version was changed
to analyze the completed match.

This supports retaining the optional reserve for further tests, not promoting
it by default or asserting causality. Next use different openings and then a
remaining-clock match. Do not spend another 50 games on an identical eight-FEN
recycle solely to claim independent strength confirmation.
