# Aspiration Trial Result

Date: 2026-12-16. Status: correct opt-in, small/mixed timing gain, not promoted.

Source `dab9b6f222a89602cce581e7c371ceebad909625` (engine unchanged since `2bee78b1ee7419bb085dc273bbbdf279eca6dff0`).
[Hosted run 49755628536](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49755628536)
passed 1206 engine test executions,15+12 Python tests,69 aspiration-reporting
sentinels, strict lint/compatibility and literal disabled-root/frozen-body guards.

All992 existing exact checks remain. Added324 exact+184 independently
reference-forced policy checks gives1500 lab checks, not unique positions.
Another80 raw-score and80 profile/plain comparisons passed. Root filters,
draw histories, mate signs/distances, failed-window inclusive boundaries,
node/time/stop interruption, warm tables and recovery were tested.

## Timings

| Context | Same Source | Pinned Control | Disabled Control |
| --- | ---: | ---: | ---: |
| PVS | 1.006490 | 0.997586 | 1.013259 |
| PVS + history | 1.011557 | 1.010446 | 1.000378 |

Ratios reference/candidate, fixed depth6, one warmup/six alternating serial
rounds after all builds. Shared-host descriptive only, not Elo/hardware
acceptance. Same-source faster rounds4/6 and6/6 respectively, but only8/11
non-short fixtures favored the candidate in either context. Kiwipete share
18.88%/29.25%, so totals are less dominated than the earlier depth5 corpus.
Preserve all slower cases and control variation.

Both contexts had19/19 depth5 and38/38 depth6 narrow windows succeed in the
standard corpus, zero retries. This does not guarantee speed: PVS already
searches many alternatives with narrow windows. Forced-failure tests and
mined/legal-walk policy gates cover cases beyond these successful windows.

## Decision

Leave aspiration opt-in and outside the preferred speed stack. A roughly1%
history-only signal with mixed fixtures is not sufficient to justify a new
match now. No width/start-depth/host/seed tuning, default promotion or version
change. All failed setup/reporting runs are retained in the JSON.

The first full engine-gate pass failed only in timing-report aggregation
(ordered dictionaries yielded zero). The corrected reporter has dedicated
dictionary/object/invalid-input sentinels; exactly one corrected complete run
was performed. Earlier Windows-CRLF and rustfmt failures were not engine
correctness failures and are also retained.

Next: compact scalar move-order keys, preserving the exact total order, rather
than more aspiration tuning. [Next preregistration](PACKED-ORDERING-PLAN.md).
[Full derived evidence](evidence/aspiration-20261216.json).
