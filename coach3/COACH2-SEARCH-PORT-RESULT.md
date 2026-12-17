# Coach2 Search Port (isolated, opt-in)

Status: fixed-depth search verified in Coach 3 Correctness run 49926223139
(job 153877656223) on d6071e6. Clock policy submitted, pending CI.
Reference: released Coach2 v2.0.0, efc9907e55ab2f4550b71d1cc767c6eb3c0932dd
(js/engine/search.js, moveordering.js, see.js, transpositiontable.js,
zobrist.js, searchconstants.js). Feature: `coach2-search` (implies
`coach2-eval`), default OFF, not used by UCI or the playing engine.

## Layout

- `src/coach2_search/pos.rs`: Coach2 position view on cozy-chess. a8=0 squares,
  signed pieces, released move flags (en passant carries only EN_PASSANT),
  castling as king two squares, copy-make stack, mailbox, released zobrist
  (xorshift32 seed 0xC9345525, EP key set after every double push),
  repetition stack (null move pushes nothing).
- `see.rs`: literal swap SEE, least valuable attacker, pins via own-king
  exposure, gives-check geometry used for ordering.
- `ordering.rs`: released score table (TT, SEE-scored captures, promotions,
  evasion king bonus, killers, history, pawn centre, check bonus), identity
  sort, staged picker.
- `tt.rs`: 2^20-entry main table and 2^18-entry qsearch table, released
  replacement rule and mate-distance conversion.
- `search.rs`: iterative deepening with aspiration, negamax and quiescence with
  every released pruning/extension rule and root policy listed in HANDOFF.
- `src/bin/coach2-search-lab.rs`: TSV jobs in, JSON per job out.

## Evidence

Local differential runs against the released JS (same JSON writer):
341 positions, 0 mismatches on best move, score, completed depth, nodes,
leaf nodes, cutoffs, PV, every root move score and bound, stop reason and the
null/LMR/SEE/LMP/RFP/singular/qTT/aspiration counters. Sets: startpos d5;
60 random game histories d5; 200 random game histories d7 (with capture bias
and knight/king shuffles for repetition history); 80 endgames with at most 10
pieces at d8. Rust release build ran the d5 set about 3x faster than Node.

CI gate (this commit): 37 fixed jobs in `reference-inputs/coach2-search-jobs.tsv`
(startpos d6, 24 game histories d6, 12 endgames d8; about 2.1M reference nodes,
singular counter 244). `scripts/coach2_search_reference.mjs` exports the
frozen JS observations; `scripts/verify_coach2_search.py` checks shape and
internal consistency of both sides, requires exact equality of every field,
and fails if the job set stops exercising any counter. Sentinels in
`scripts/test_coach2_search.py`. Rust unit tests pin the released LMR table
(`tests/data/coach2-lmr-table.txt`, dumped from the released formula), five
zobrist keys and two complete search results.

## Independent Check (Muse lab 3)

Muse re-ran the port read-only and reported 110/110 exact search jobs and
exact evaluation on every position the Rust parser accepts. The same 110 jobs
were re-exported here from efc9907 with `coach2_search_reference.mjs` and pass
`verify_coach2_search.py` (2,554,033 nodes). See
[MUSE-REFERENCE-LAB3-RECEIPT.md](MUSE-REFERENCE-LAB3-RECEIPT.md).

## Clock Policy (verified)

`clock.rs` ports the time-management half of released `handleGo`
(js/uci/uciengine.js): allocation, soft/hard deadlines, scaled plateau gate,
depth-1 shortcuts for one legal move or mate in one, go depth/movetime and the
unsupported go forms. `coach2-search-lab --clock` prints each plan without
searching. `scripts/coach2_clock_reference.mjs` drives the released UciSession
(OpeningVariety off, search stubbed) on `reference-inputs/coach2-clock-jobs.tsv`
(815 go commands in 3 seeded sessions plus edge cases) and
`scripts/verify_coach2_clock.py` requires exact equality. Local: 0 mismatches
on 1,206 commands plus the 815-row set. CI: run 49930805104, job
153893527629, SUCCESS on ac6343b.

## UCI Front End (verified)

`src/coach2_search/uci.rs` and the opt-in binary `coach2-uci` (needs
`--features coach2-search`; the default `coach3` binary is unchanged) port the
released UciSession protocol around the ported search and clock: `uci`,
`isready`, `ucinewgame`, `setoption` (Hash 1..512 default 256, Move Overhead,
Clear Hash, MiddlegameBoost, SoftIterationPct and the three plateau-gate
options, with the released rejection messages), `position startpos|fen ...
moves ...`, `go` and `quit`. `position` resets both tables to fresh, as the
released fast-position mode does; Clear Hash keeps the table age. Output is
the released single `info depth .. score cp|mate .. [bound] nodes .. pv ..`
line with a side-to-move score, then `bestmove`; errors print `info string`
and `bestmove 0000`, as uci.js does, except a refused `position` command,
which by the user's 2026-12-17 decision prints nothing; every later `go`,
until an accepted `position` or `ucinewgame`, answers `info string No valid
position: the last position command was refused` and `bestmove 0000`. Both
verifiers apply this as an explicit policy row (listed under `policyRows`),
never as a waiver.

`scripts/coach2_uci_reference.mjs` sends `reference-inputs/coach2-uci-script.tsv`
(327 commands: 4 seeded game sessions sampled from the clock set plus an edge
session) to the frozen UciSession with OpeningVariety off.
`scripts/verify_coach2_uci.py` runs the Rust binary one process per session and
requires every response line to be identical on 316 rows (go depth, depth-1
shortcuts, terminal positions, errors, option rejections). The 10 timed rows
are checked for shape and a legal best move only, because wall-clock stops
depend on machine speed. The `uci` answer must list every released option
in released order (OpeningVariety, OpeningCaroD5, OpeningWeights and
Telemetry are ported; see OPENING-VARIETY-PORT.md and the ledger). Local and CI (run 49935406218, job 153909479149): PASS, 0
mismatches. Sentinels: `test_coach2_uci.py`. First comparison with released
Coach2: [COACH2-COMPARISON-RESULT.md](COACH2-COMPARISON-RESULT.md).

## Limits

- Timed search is not compared end to end: plans match, but wall-clock stops
  depend on machine speed, so node-level parity is only checked at fixed depth.
- The search lab uses 32 MB hash; `coach2-uci` uses the released 256 MB default.
- Rust refuses unreachable FENs that the released JS accepts (and positions
  with touching kings). Like any refused `position`, they print nothing and
  leave no position to search, so `go` answers `bestmove 0000`. Games from
  legal openings cannot reach such positions.
- No lowerbound/upperbound UCI line occurred in the script, so the bound
  suffix is ported but not yet compared against the released output.
- OpeningVariety's random draw uses process-seeded `RandomState`, not
  2.0.0's `Math.random` sequence (see OPENING-VARIETY-PORT.md). No strength
  claim and no default change.
