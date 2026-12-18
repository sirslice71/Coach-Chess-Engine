# Coach4 KS merge: status

Branch `codex/coach4-ks-merge`. Codex ported 3.1.0's king safety (8be187e)
as the optional `coach3-king-safety` feature; Claude took it over on
2026-12-18 at Codex's handoff (`CLAUDE-KS-MERGE-HANDOFF.md`).

## Done
- Codex's CI run 50404152378 (engine tip 191e870): passed. Tests in three
  builds (default 83, coach4-nnue 152, coach4-nnue + KS 156) and the 37 + RC57
  fixed-depth comparisons were identical, with the hand-made test net only.
- Merged coach4/nnue at 55e345a (QB tag, overnight queue, packs). Clean merge.
- Stale scores after a change of evaluation, from Codex's code reading:
  `KingSafety` and a successful `EvalFile` change now clear both TTs, the
  static-eval cache and correction history (`Search::forget_evaluation`).
  Searches after `ucinewgame` are unaffected (it already reset them).
- `eval` shows the hand-written score with king safety, as search uses it.
- Tests added in `coach2_search::uci::king_safety_option_tests`: option
  listing, validation and persistence (ucinewgame, Clear Hash, EvalFile);
  explicit on equals default; off changes the hand-written search; a loaded
  net ignores KingSafety (two random nets); toggling KingSafety or switching
  EvalFile between searches equals a fresh session; `eval` includes the term.
- Local runs: cargo test passes in six feature sets (no features; corrhist;
  corrhist+nnue 152; corrhist+KS 154; nnue+KS 164; corrhist+nnue+KS 164);
  clippy -D warnings clean with all targets in those sets and with
  coach4-nnue-embed; fmt clean.
- Local parity, 37 native-depth jobs: fallback identical to 8be187e; with a
  net, identical to coach4/nnue 55e345a and KingSafety off identical to on,
  for five nets: the hand-made net, two random trained-size nets
  (`make_random_net.py`: 256 wide QB 64, 512 wide QB 128) and two nets
  exported by bullet's own exporter (QB 64 and QB 128 with the 0.99 clip).
- `verify.py` now compares against 55e345a, runs all nets above that do not
  need bullet, adds the KingSafety-off check, and takes trained nets from
  `COACH4_EXTRA_NETS`.

## Left
- Sir's trained net is not in the cloud, so no trained net has been run
  through `verify.py`. On his PC, with Python and python-chess:
  `set COACH4_EXTRA_NETS=G:\coach4\coach4\trainer\checkpoints\coach4-768x256-40\quantised.bin`
  then `python coach4\ks-merge\verify.py` from the repository root, after
  checking out 8be187e into `.release31` and 55e345a into `.nnue-base`.
  The code path makes a difference unlikely: king safety is added after the
  net's early return.
- Whether king safety helps the NNUE build: it cannot with a net loaded
  (tests show identical search). It only matters for `EvalFile none`.
- No tag, release, merge into coach4/nnue, or games. Sir decides.
