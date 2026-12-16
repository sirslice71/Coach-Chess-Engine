# Batched Pawn Source Result

Date: 2026-12-16. Status: correct, small secondary opt-in, not primary-promoted.

Source `5a405a27aa99dfce8f8736f6163828abeed68f3a`;
[run 49788292301](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49788292301)
passed837 test executions, all1072 exact checks, strict/profile/compatibility/
frozen boundaries and exact source-bit/sequence oracles. Both colors covered
all8192 square pairs,8192 arbitrary bitmap cases,2560 legal boards and special
EP/pin/promotion/check positions. No changed legal choice/search node.

Attack API calls10872839->5585929 base (48.62%) and4172873->2136022
history (48.81%). Extra911675/353644 bulk map constructions cover5286910/
2036851 pawn bits; saved calls equal those bits exactly. This is not free CPU work.

| Context | Same Source | Pinned |
| --- | ---: | ---: |
| Full packed base | 1.008849 | 1.014476 |
| PVS/history | 1.009220 | 1.009863 |

Fixeddepth5,six alternating measured rounds after one warmup/all builds.
Same-source8/11 base and7/9 history non-short cases faster,pinned7/11 and9/9.
Still onlyabout1% corpus effect, short cases/shared-host/control variation and
Kiwipete50/54% share retained. Do not multiply ratios across experiments or
infer hardware/Elo acceptance. Keep as secondary opt-in; preferred setup does
not require it. Short scratch/aspiration/cache/check-eval/heaps remain OFF.

First helper-placement guard failure and formatting failure are retained;
the literal priority/source formulas were not waived or modified. No new match,
tuning/default/version/main/release/local change.

Next inspect compact TT score storage while keeping entry count/hash indexing/
keys/bounds/replacement fixed. Prove score safety and locked-library material
limits, not a larger effective TT experiment. [Prospective protocol](TT-COMPACT-PLAN.md).
[Full derived evidence](evidence/q-pawn-source-20261216.json).
