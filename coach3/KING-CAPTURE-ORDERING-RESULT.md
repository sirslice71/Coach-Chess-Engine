# King Capture Ordering Result

Date: 2026-12-16. Feature `king-capture-ordering`, default OFF.
Verified source `446cfecb039bf762b184cf2abf41701ced3a2576`;
engine unchanged since `c0201749e6bcf4f7d99a7f4d690a2e299ceeed82`.
[Successful run](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49822931048),
artifact17016140130. [Full evidence](evidence/king-capture-ordering-20261216.json).

## Correctness

1458 test executions, strict formatting/Clippy, original frozen default,
ordering and quiescence guards, compatibility/counter gates passed.
1072 original transparent checks with king OFF,200 additional exact preservation
and264 independently reference-forced policy checks=1536 lab checks.
160 raw numeric score and120 profile/plain checks also passed.
Counts are correlated executions,not independent statistical samples.
Legacy20 corpus unchanged;10 separate king roots preserve audited full histories.
Only ordering attacker rank changes King20000->1000; material/evaluation,
clocks,pruning,legal choices,TT policy,version and defaults unchanged.

## Descriptive Timings

Fixed depth6,1 excluded warmup/6 alternating serial measured repeats after
all builds,standard20 corpus; full packed stack,with/without PVS/history/reserve.
Pawn batching,short scratch,compactTT,aspiration,cache/check-eval/heaps OFF.

| Comparison | Median reference/candidate |
| --- | ---: |
| Base same-source | 1.380781 |
| Base pinned | 1.379285 |
| Base disabled preservation | 1.000477 |
| History same-source | 1.170917 |
| History pinned | 1.163957 |
| History disabled preservation | 1.003381 |
| Base king-only secondary | 1.233774 |
| History king-only secondary | 1.100008 |

Same-source elapsed reductions27.58%/14.60%,all6 repeats faster in bothcontexts.
All11 non-short standard fixtures faster in bothcontexts; many other fixtures
below10ms and noisy. Kiwipete has a large gain (2.46xbase/1.45xhistory),so corpus
aggregate is not a uniform speedup. Search tree intentionally differs; this is
not NPS,an Elo estimate,hardware acceptance or proof of better play.
Per-position samples,short counts,shares,regressions and control drift retained.

## Failed Setup Runs And Decision

Initial strict rustfmt failure corrected using hosted formatter output.
Next an old exact comparator oracle lacked the intentional king delta; fixed
only its enabled expectation,not default formula or test coverage.
Run49814204914 passed all deterministic gates then failed before usable timing:
timing role names shadowed binary map. Harness-only repair added a regression
sentinel. No speed reroll/treatment/value/seed/margin tuning; full history inJSON.

Promising enough for one bounded paired-color smoke against the same primary
stack without king ordering. Still experimental; do not promote defaults.
Keep original neutral packed smoke and all negative hypotheses.
