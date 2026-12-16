# Short Scratch Result

Date: 2026-12-16. Status: correct but not a supported speed candidate.

Source `4347da81958cfaab626491d8bd9559750e340fc1`;
[run 49781263939](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49781263939)
passed806 engine tests and all1072 exact comparisons, strict/release/profile/
compatibility/frozen-body gates. Every existing non-timing counter agrees.
65 reporting sentinels and15+12+16 Python tests passed.

Logical scratch slots fell207675392->34487552 (83.39%) base and
95960832->19033152 (80.17%) history. Short routes covered88.95%/85.51%
of nontrivial sorts. Sorts/moves and key order remain identical. These are
logical initialized array slots, not hardware store counts or CPU proof.

| Context | Same Source | Pinned |
| --- | ---: | ---: |
| Base packed stack | 1.000357 | 1.013044 |
| PVS/history packed | 0.991917 | 0.993509 |

Reference/candidate time ratios, same fixeddepth5/six alternating measured
rounds after warmup/all builds. Six of11 base andeight of9 history non-short
fixtures slower same-source; pinned history all9 slower. Disabled andA/A
variation, short cases andKiwipete domination retained in theJSON.

Do not add packed-small-scratch to preferred setup. Keep packed-ordering itself,
whose earlier broad result remains separate evidence. No threshold/host/seed
tuning, match, default/version/main/release/local change. Formatting-only first
failure retained, no tests waived.

Next independent transparent hypothesis: batched geometric pawn-origin masks
inside the source-mask stage, replacing per-pawn attack-table calls while
requiring the exact same source bits and full legal sequence. Short scratch
stays OFF. [Prospective protocol](Q-PAWN-SOURCE-PLAN.md).
[Full evidence](evidence/small-scratch-20261216.json).
