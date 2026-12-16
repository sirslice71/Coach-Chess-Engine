# Coach2 Versus Coach3 Paired Comparison Plan

Goal step 5: compare the intended full Rust candidate with released Coach2 on
independent paired openings. This plan is committed before any comparison game
is played. Settings below are fixed; a disappointing result is not a reason to
change them, rerun with another seed, reorder openings or drop games.

## Engines

- Reference: released Coach2 v2.0.0, frozen commit
  efc9907e55ab2f4550b71d1cc767c6eb3c0932dd, run as `node uci.js` (the released
  `coach-uci.exe` and `coach-uci.cmd` are launchers for the same script).
  `setoption name OpeningVariety value false`, because its random opening
  choice is not ported and would make the pairs unequal.
- Candidate: `coach2-uci` built from this branch with `--features
  coach2-search` (the Rust port of the released evaluation, search, clock and
  UCI front end). The default `coach3` binary and default features are not
  changed by this comparison.

## Justifying evidence

The candidate is a port, so the comparison only runs after these gates pass on
the same source: full evaluation (run 49920906484), node-for-node fixed-depth
search (run 49926223139), clock policy (run 49930805104) and the UCI front-end
gate (327 scripted commands against the frozen UciSession). The comparison job
needs the verify job, rebuilds `coach2-uci`, and reruns the UCI gate on the
exact binary it plays.

## Fixed settings

- 24 held-out starts from `reference-inputs/coach2-comparison-openings.tsv`,
  12 plies each, played in file order, each with colors swapped: 48 games.
  `prepare_coach2_comparison.py` checks with the external rules library that
  every start is legal, distinct and not one of the 16 smoke starts used by
  earlier runs.
- Genuine clock: 8 seconds plus 0.08 seconds per move for each side,
  CuteChess `timemargin=0`, Hash 256 MB for both, one game at a time, no
  pondering, draw adjudication after 150 moves, no resignation adjudication.
- CuteChess 1.5.1 pinned by archive size and SHA256, seed 20261217.
- Trigger: a commit message containing `[coach2-compare]`. One bounded run per
  candidate source.

## Validation

`validate_coach2_comparison.py` (chess 1.11.2) must pass or no result is
reported. It replays every position sent, checks every PV and best move is
legal, rejects null moves, time losses, crashes, disconnects, illegal-move or
rejection messages, unexpected `go` fields, a wrong increment, a search longer
than the mover's clock (10 ms transcript slack), missing Hash 256 or Coach2
OpeningVariety off, and any Coach2-only option sent to Coach3. It then checks
the PGN: 48 games, each start played once with each color, legal moves, a
decisive result only by checkmate, and the move cap.

## Interpretation

- This is a bounded smoke on hosted hardware, not acceptance, promotion or a
  precise Elo. The report gives score, W/D/L, pair outcomes and a rough 95%
  interval from pair scores.
- Both engines run the same algorithm, so the comparison mainly measures how
  much the faster Rust implementation gains at one clock, plus clock safety.
- Any validation failure is a result in itself (protocol or clock safety) and
  is recorded, not retried until it passes.
- Default promotion still needs the user's approval and stronger evidence.
