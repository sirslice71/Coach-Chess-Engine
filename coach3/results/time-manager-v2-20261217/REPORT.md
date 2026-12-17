# TimeManagerV2: Default-Off Experiment

## Status

- Branch: `codex/coach3-time-mgmt`.
- Requested base `ac18203`: `ac182039e4f7a2fd23cf1833cb71c819cbf98a4c`.
- Tested source: `29d75b55d365ac16d0b28c000f32e8ccc597da35`.
- [Green CI run](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50142617595), job `154618702513`.
- New UCI option: `option name TimeManagerV2 type check default false`.
- No merge or PR; no writes to `codex/coach-3.0` or `codex/coach3-draw-fixes`. No version, evaluation, ordering, pruning, correction-history or release changes.

Motivation: the Lichess review found nine losses ending with at least 40% of the starting clock still showing, seven at 60+2. That is evidence for investigating clock use, not proof that these heuristics improve strength.

## Implementation

Only three engine files changed: `src/coach2_search/clock.rs`, `search.rs`, and `uci.rs`.

- Only full clock-mode searches enable V2. Fixed depth, fixed movetime, terminal positions and the existing single-move/mate-in-one shortcut retain their old behavior even when the option is true.
- At the root, count main-search and quiescence visits per move, including PVS and aspiration retries. Reset counts at each depth. Only completed-depth information changes the soft target; partial iterations do not manufacture a confidence signal.
- From depth 3, linearly scale the soft target from 1.15 at best-move share <=50% to 0.75 at >=90%. Between those endpoints, interpolate.
- Compare consecutive iteration scores in root-side perspective. Falling factor is `1 + min(max(previous-current, 0) / 200, 0.50)`: a 50-cp fall adds 25%, a 100-cp fall adds 50%, larger falls are capped. Rising/flat scores add nothing. Ignore mate-class transitions.
- Keep the existing best-move stability factors. Replace the old coarse 30-cp/1.25 eval-drop multiplier only while V2 is enabled, rather than stacking two falling-eval rules.
- Anchor each adjustment to the original soft span, not the previous adjusted deadline, so boosts do not compound.
- Clamp the adjusted soft span to 95% of the original hard span. The hard allocation and Move Overhead are not increased.
- While enabled, check the hard deadline at every existing search-entry deadline hook rather than only every 1024 main nodes; also check before each root tie-verification row. This safety polling is part of the experimental treatment and has a runtime cost to measure.
- No external engine source was copied; these are independently implemented high-level ideas.

Root integration beyond allocation is limited to `Search.search_root`, per-root accounting in `search_iteration`, and clock guards in `check_deadline`/`verify_root_tie`. Main search, qsearch, evaluation and move-ordering algorithms are unchanged.

## Default-Off Compatibility

Formatting, strict lint and all scheduled CI checks passed. **1,271 Rust test executions** passed, including seven new Rust tests (counts include repeated feature configurations). Two Python option-contract tests also passed.

Standard release and PGO x86-64-v2 both pass the existing accepted parity contracts: 37 search jobs, 815 allocation rows, 327 UCI commands and 280 virtual-clock rows, with zero new behavioral mismatches. Existing accepted draw/refused-position policy rows remain exactly pinned; they were not changed for this experiment. Evaluation parity, 149 opening scenarios / 5,252 replies, and the frozen default/normalized TT guards passed too.

A new advertised option necessarily changes the `uci` handshake. All old declarations and their order remain exact; the one extra declaration is asserted once, default false, immediately before `uciok`. The small `verify_time_manager_uci.py` adapter requires this exact addition, then invokes the original unedited UCI/opening verifiers. It does not waive any searched answer, timing row, book move or existing option. Adversarial tests reject missing, duplicated, reordered, default-true and unknown extra declarations.

Thus behavioral corpus parity is unchanged when disabled, with the explicit, unavoidable protocol addition above. This is not a claim that all possible real-clock games are universally identical despite compiler/scheduler timing differences.

## Enabled Clock Examples

All figures below are milliseconds from search start. These use the existing deterministic virtual clock (0.01 ms per main-search node), Hash 1 MB, not wall-clock benchmarking. Root effort itself counts main and quiescence visits. Initial soft and hard allocations are unchanged; only the adaptive soft stopping target changes: base soft x retained stability x node factor x falling factor, then capped at 95% of hard.

| Position / clock | Depth | Initial soft | Stability | Best share | Node factor | Falling factor | New soft | Hard |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| start-10plus01 | 4 | 88.00 | 0.85 | 24.9% | 1.150 | 1.315 | 113.12 | 160 |
| middle-60plus2 | 6 | 2248.40 | 0.60 | 42.5% | 1.150 | 1.170 | 1815.13 | 4088 |
| ending-120plus1 | 8 | 3155.90 | 1.30 | 26.9% | 1.150 | 1.205 | 5451.10 | 5738 |

Positions:

- `start-10plus01`: normal start position, White, 10 seconds + 0.1 seconds/move.
- `middle-60plus2`: `r3k2r/pppq1ppp/2npbn2/4p3/2B1P3/2NP1N2/PPPQ1PPP/R3K2R b KQkq - 6 9`, Black, 60+2.
- `ending-120plus1`: `r2k4/7b/2n5/3K4/1p6/8/1B4B1/8 w - - 2 34`, White, 120+1.

The ending depth-8 adjustment hits the 95% cap: 5,451.10 ms versus hard 5,738 ms. Full per-depth observations are in [time-manager-v2-samples.json](time-manager-v2-samples.json). Final elapsed virtual times were exactly 160, 4,088 and 5,738 ms respectively: no sample exceeded its hard budget. All three attempted another iteration and ultimately stopped hard; soft changes do not guarantee a particular real elapsed-time saving.

Controlled factor checks also cover the dominant-best case: with a 550-ms base soft span and stability factor 1, 90% share produces 412.5 ms; 20% share produces 632.5 ms; the same low share with a 50-cp eval fall produces 790.625 ms. Extreme combinations clamp below hard. The bound test exercises 4,242 combinations of hard span, share and score drop.

**Hard-limit qualification:** the allocation invariant is guaranteed by the clamp, and enabled search polls cooperatively at each entry (including tie verification). These are not hard-real-time OS guarantees: scheduling pauses and non-preemptible work such as allocation, evaluation and move generation can still overshoot a wall-clock target. Preserve overhead and require no time forfeits in real-clock confirmation. The virtual test permits at most one 0.01-ms clock quantum plus floating-point tolerance; the recorded samples needed none.

## Suggested Trial

Starting constants are the implemented ones: minimum depth 3; share endpoints 50%/90%; node factors 1.15/0.75; falling-eval divisor 200 cp; falling factor capped at 1.50; soft cap 0.95 of hard.

1. Run a paired-opening SPRT at **10 seconds + 0.1 seconds/move**, H0=0 Elo, H1=+5 Elo, alpha=beta=0.05. Use the same tested binary/build on both sides, `TimeManagerV2=false` versus `true`, one core and Hash 256 MB. Disable opening variety and external books; swap colors for each start. Keep all other settings identical. A small effect may require many thousands of games.
2. Confirm at **2:00+1 (120 seconds + 1 second/move)** with independent paired openings; start with at least 400 games and report a paired confidence interval, time usage and forfeits/crashes/illegal moves. Four hundred games is a regression screen, not proof of a +5 Elo gain; extend if inconclusive.
3. Keep default false unless both stages support acceptance. Do not bundle correction history or other search changes into the same comparison.

No SPRT or playing-strength match was run in this task. CI proves regression compatibility and bounded policy behavior, not an Elo gain. Hosted artifact `17160910801` contains the raw CI reports; this committed JSON preserves the clock observations beyond its expiry.
