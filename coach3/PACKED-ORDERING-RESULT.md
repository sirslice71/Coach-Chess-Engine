# Packed Ordering Result

Date: 2026-12-16. Status: promising opt-in; not default-promoted.

Source `500c60871c3f1d763d17d3f5b2e07ca9cfc1eebc`; pinned control `dab9b6f222a89602cce581e7c371ceebad909625`.
[Hosted run 49766323831](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49766323831)
passed790 engine test executions, all992 prior exact checks plus80 additional
mined-history exact comparisons, strict Clippy/full release/compatibility,
all non-timing counter equality and literal disabled sort/root/q/eval/layout
guards. Direct complete move-order oracles cover2560 legal seeded boards,
special moves and all square/promotion roundtrips.

Actual256-entry scratch sizes: ordinary3072 bytes, history4096, packed2048.
The scalar key preserves the complete signed priority/history/from/to/promotion
total order, and includes the move losslessly. No heap allocation/unsafe,
priority tuning, search-tree, eval, clocks, defaults or version change.

## Hosted Timing

| Context | Same Source | Pinned |
| --- | ---: | ---: |
| Base source-mask stack | 1.171898 | 1.187219 |
| PVS + history + reserve | 1.211204 | 1.202121 |

Reference/candidate time ratios, depth5, six alternating serial measured rounds
after one excluded warmup and all builds. All four candidate comparisons favor
packed6/6 rounds; all11 base and9 history non-short fixtures favor it.
That is about14.67%/17.44% less same-source corpus time, not an Elo estimate.

Kiwipete contributes49.94%/54.44% of same-source reference time; smaller
fixtures and short cases are retained, not pooled into a confidence interval.
Ordinary disabled control ratios1.001656/0.990651, versus A/A1.001253/
1.001525, with mixed positions. Do not call this proof of zero default-path
regression or hardware acceptance.

Keep the candidate opt-in. Next is one bounded32-game fixed200ms paired smoke
with both builds using the same preferred history/source-mask stack and only
packed-ordering added to the candidate. No margin/seed retry or default
promotion. [Match preregistration](PACKED-SMOKE-PLAN.md).
[Complete derived evidence and retained setup failures](evidence/packed-ordering-20261216.json).
