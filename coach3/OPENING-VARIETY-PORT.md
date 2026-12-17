# OpeningVariety Port Result

Branch: `codex/coach3-opening-variety`.
Base: `6664bf1551107ccdd4ca2a1ad79038d34dfb6092`, the observed head of `codex/coach-3.0` at task start.
Tested source: `00935d657f3c12a5d5353898412ae541d9c41de0`.
Reference: released Coach 2.0.0 / `efc9907e55ab2f4550b71d1cc767c6eb3c0932dd`.

[Successful full CI](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50005340913):
job154141330646, artifact17095092394 (seven-day retention).
[Durable evidence](evidence/opening-variety-port.json).

## Ported Behavior

- OpeningVariety, OpeningCaroD5 and OpeningWeights: exact released names,
  types, defaults, advertisement order, boolean handling and rejection strings.
- All five default weighted rows, relative floating-point weights, zero entries,
  SAN/UCI tokens, replacement/duplicate rows and transactional rejection.
- JavaScript Number parsing, including radix rounding and finite-value checks;
  ECMAScript whitespace, not Rust's different Unicode whitespace class.
- Explicit standard-start position/history gating, clock/movetime routing,
  unchanged depth/unsupported-go handling, and neutral no-search book output.
- Caro-Kann d5 continuation with the released check/legal/SEE guard.
- Telemetry book response and newgame/hash/position state behavior.
- No environment rollback switches, as requested.

Implementation is confined to the private opening module and narrow UciSession
integration. Search, evaluation and clock algorithms, Cargo defaults/dependencies,
version, the bootstrap binary and all released JavaScript remain unchanged.

## Verification

- 149 independently exported released-reference scenarios; 5,252 replies;
  81 book scenarios; zero mismatches.
- Exact option lines/order and errors; every sampled complete book response
  must be one the released implementation permits for that position/settings.
- All White first moves and Caro White replies, custom/bad tables, radix/Unicode,
  toggles, FEN/history gating, unsupported/depth commands and book telemetry.
- Deterministic 10,000-draw grids on every default row pin weights and thresholds;
  zero/boundary/overflow tests, transactional parsing and three Caro guard failures.
- Book move does not search or mutate position; depth-on/off results identical.
- Strict rustfmt/Clippy, 1,252 Rust test executions, full default/feature CI,
  all1,072 frozen search comparisons, retained210x47 full-evaluation parity.
- Existing327-command UCI gate:316 exact,10 timed-shape,1 complete option list;
  zero mismatches. Existing280 virtual-clock jobs:zero mismatches.

Existing deterministic UCI and virtual-clock tests now explicitly turn
OpeningVariety off on BOTH sides, just as their frozen reference already did.
The lab change is one setup command in --vclock mode, not a clock/search change.
No score, node, PV or telemetry oracle was refreshed or waived. Initial
formatting failures and the first20 virtual-clock setup mismatches are retained
in the evidence file. New opening checks run before the longer regression stage.

## Randomness And Limits

Math.random does not define a portable algorithm or seed/sequence contract.
Rust uses process-seeded standard-library RandomState mapped to a uniform53-bit
fraction. The random sequence is not identical; weights, threshold/subtraction
selection rules, default tables and permitted outcomes match. No new dependency,
seed option or env switch was introduced. The tested cases are evidence, not an
exhaustive proof for every possible input string or a playing-strength claim.

## Merge Notes

No commits/pushes were made to codex/coach-3.0, main or releases. This branch is
ready for Claude to merge; no merge or default-feature promotion was performed.
The shared workflow adds only this branch trigger, formatter diagnostic paths
and the opening checks. Existing option checking was strengthened to require
all option lines in exact order, rather than exempt the formerly unported options.
No matches or further engine improvement work are part of this task.
