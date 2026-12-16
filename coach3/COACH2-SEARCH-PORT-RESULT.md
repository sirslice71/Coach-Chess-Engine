# Coach2 Search Port (isolated, opt-in)

Status: submitted, pending Coach 3 Correctness CI. Not accepted until CI passes.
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

## Limits

- Fixed-depth only. Deadlines, plateau gate and partial adoption are ported
  but timed behaviour is not yet compared; the clock policy port is next.
- Hash size is the released default (32 MB); other sizes are not compared.
- No strength claim and no default change.
