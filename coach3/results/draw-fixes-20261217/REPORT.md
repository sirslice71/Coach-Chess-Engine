# Coach3 Draw Fixes: Held, Not Integrated

## Status

- Branch: `codex/coach3-draw-fixes`.
- Base: `a1f24c6ce97280780d22adc04ad8176d0b95b349` (Coach3 core head observed when this task began).
- Tested source: `d93af9aeb231c9111467b017ae196e626f326689`.
- Released Coach2 oracle: `efc9907e55ab2f4550b71d1cc767c6eb3c0932dd`, tag `v2.0.0`.
- HOLD: do not merge or open a PR into `codex/coach-3.0`. Sir requires faithful Coach2 parity first and a later combined, measured treatment of these two fixes.
- No commits or pushes were made to the core branch, main, or releases.

## Engine Changes

1. At a rule-draw leaf, check for checkmate before returning zero. Applied before TT probing in both negamax and quiescence. A mating move that brings the halfmove count from 99 to 100 now wins.
2. Recognize conservative material-only dead positions using the existing board bitboards: K/K; K+B/K; K+N/K, either color; bishops-only positions where every bishop is on the same square color, including promoted bishops.
3. Do not classify KNN/K, opposite-color bishops, bishop+knight, knight-versus-knight, or positions containing pawns, rooks or queens as dead. This is not an exhaustive FIDE dead-position/fortress solver.

Engine files are only `src/coach2_search/pos.rs` and `src/coach2_search/search.rs`. No evaluation, search pruning, UCI options, time allocation, version, dependencies, or release assets were edited. Search choices, PV lengths, node counts and derived virtual-clock stops can change as a consequence of corrected draw scores.

## Tests

Five new unit tests cover the exact-100 mating child in both main and quiescence search; root mate searches at halfmoves 98/99 and depths 1/3; material draws at root/main/quiescence for both sides; non-dead counterexamples; and an ordinary non-mate fifty-move draw.

The existing singular-endgame snapshot keeps its released score, best move, PV, root row, and heuristic assertions. Its nodes/leaves/cutoffs are deliberately updated from 42321/44413/8686 to 42318/44395/8682 because dead leaves terminate early. That change is documented in the test, not ignored.

## Verification

[Full hosted run](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50088432824), job `154427789222`, on tested source above:

- Formatting and all scheduled strict Clippy configurations passed.
- 1,257 Rust test executions passed, zero failed or ignored. This counts executions across feature configurations, not unique tests.
- Default, experimental, focused source-mask/cache/batch/TT tests and frozen production-boundary checks passed.
- 992 exact frozen depth/node/score/bestmove/PV comparisons passed; normalized compact-TT verification passed.
- Frozen Coach2 foundation (56 positions, 768 table values, 1,921 rounding cases) and full evaluation component parity (210 rows) passed.
- OpeningVariety reference checks passed without mismatches.
- Clock-planning parity: 815/815 rows unchanged.
- Fixed-depth search: 35/37 rows fully identical; the two differing rows retain every field except node/leaf/cutoff counts.
- UCI: 312/327 rows pass their existing exact/shape/options modes. The two pre-existing refused-position policy rows remain baseline policy, not new draw exceptions.
- Virtual-clock: 256/280 rows fully identical.

**Overall CI is red**, exclusively at the existing strict search, UCI and virtual-clock parity validators. These still require literal Coach2 behavior, including its bugs. No waiver, weakened assertion, or replacement green gate was added. The workflow runs all strict validators before reporting failure so one expected mismatch cannot hide later failures. Optional match/analysis jobs were not requested and remain skipped.

The report-only inventory saves complete released/candidate search and virtual-clock records in `parity-differences.json`, and full expected/actual response diagnostics for all UCI differences. The hosted artifact `coach3-king-ordering` (`17133019862`) additionally contains the complete generated references and reports; it expires 2026-12-24, so use the committed inventory for durable evidence.

## Every Intentional Parity Difference

### Fixed-Depth Search (2)

`end-e3`, `end-e9`.

Both keep the same move, score, PV, root scores/bounds and heuristic counters. K/K or dead-minor leaves now terminate without further expansion.

### UCI (15)

`u3`, `u40`, `u58`, `u79`, `u120`, `u140`, `u179`, `u193`, `u222`, `u232`, `u271`, `x23`, `x32`, `x34`, `x38`.

- `x23`: the existing exact boundary position changes from `score cp 0` to `score mate 1`; move `b1b8` is unchanged.
- `x38`: the underpromoted K+N/K position changes from a spurious nonzero evaluation to zero, and its chosen move/PV changes.
- Other affected rows either reach bare kings after capturing a queen, or reach dead material deeper in the tree. Node/PV differences and zero scores are the intended consequences, not option/time-management edits.

### Virtual Clock (24)

`kpk.c10.n2000`, `kpk.c10.n6000`, `kpk.c10.n20000`, `kpk.c10.n60000`, `kpk.c121.n2000`, `kpk.c121.n6000`, `kpk.c121.n20000`, `kpk.c121.n60000`, `kpk.c100.n2000`, `kpk.c100.n6000`, `kpk.c100.n20000`, `kpk.c100.n60000`, `kpk.c2.n2000`, `kpk.c2.n6000`, `kpk.c2.n20000`, `kpk.c2.n60000`, `mate_kq.c10.n6000`, `mate_kq.c10.n20000`, `mate_kq.c121.n6000`, `mate_kq.c121.n20000`, `mate_kq.c100.n6000`, `mate_kq.c100.n20000`, `mate_kq.c2.n6000`, `mate_kq.c2.n20000`.

These are the KPK and KQK families: pruning dead-material descendants changes the number of nodes needed for a depth and therefore the depth/stop/stability observations on a node-driven virtual clock. Clock-planning code is unchanged and all 815 planning rows still match.

No additional mismatches were observed in the exercised checks. This is finite regression evidence, not a claim that every possible search or real-clock game is unchanged.

## Later Integration

Rebase this small draw treatment onto the eventual faithful Coach3 base, rerun the gates, and explicitly review the intentional parity policy then. Do not treat a held correctness branch as a strength or speed acceptance. No match was run and no performance or Elo claim is made.
