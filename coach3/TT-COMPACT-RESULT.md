# Compact TT Result

Date: 2026-12-16. Status: correct memory option; speed inconclusive.

Source `213f190ba0ef8938b82f94a7faee25777479529b`;
[run 49795223723](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49795223723)
passed881 test executions,all1072 exact checks and all strict/profile/
compatibility/frozen gates. Locked parser material limits/HCE bound27910
were confirmed, plus6144096 score/ply normalization roundtrips and all256
Hash-count/index policies. Full keys,bounds,optional moves/lifecycle preserved.

At Hash32:1048576 entries retained,24->16 bytes each,one backing buffer
25165824->16777216 bytes (24->16MiB),33.33% less. This is not a larger TT,
allocator/process memory measurement or sum of20 simultaneous tables.
Every prior operation counter/node/root/raw score/PV remained identical.

| Context | Same Source | Pinned |
| --- | ---: | ---: |
| Full packed base | 1.006570 | 1.004699 |
| PVS/history | 1.014466 | 0.984247 |

Six alternating measured rounds atdepth5 after warmup/builds. Same-source
10/11 base,9/9 history non-short fixtures faster,but pinned history8/9
slower. Preserve control/A/A drift andKiwipete domination; do not select one
favorable comparison or infer hardware/Elo acceptance.

Keep tt-compact optional for its demonstrated memory reduction, outside the
preferred speed stack. No match, entry-count increase,score clipping,reroll,
default/version/main/release/local change. Formatting-only first failure
retained. [Full evidence](evidence/tt-compact-20261216.json).

Next profile-only TT-first ordering opportunity audit. Measure actual main
sorts,TT-first eligible/cutoffs,conservative tail keys and total-key denominator,
before deciding whether deferred sorting is worthwhile.
[Preregistered diagnostic](TT-FIRST-DIAGNOSTIC-PLAN.md).
