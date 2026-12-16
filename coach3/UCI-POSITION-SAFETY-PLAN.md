# UCI Invalid-Position And Halfmove Metadata Safety

Prospective scope: Claude F2-2, not a search strength or draw-policy treatment.

## Required Behavior

1. Preserve transactional position parsing, but mark a UCI session unusable after any rejected position command. Stop/join an old worker first, so its bestmove precedes the rejection diagnostic. Subsequent go emits a diagnostic and bestmove0000 without launching a search.
2. d must not present a stale board as current. Valid position or ucinewgame recovers; isready, stop, Clear Hash and Hash do not recover invalid state.
3. Accept otherwise legal six-field FENs whose unsigned halfmove counters exceed Cozy0.3.4's100 limit. Preserve actual u64 metadata in Position, normalize ONLY Cozy's internal counter to100, and leave all remaining board legality checks in Cozy. Malformed/overflowing counters remain rejected.
4. Maintain actual metadata through quiet/pawn/capture/castling moves, clone, history and undo. Reject reversible counter overflow transactionally; allow a legal resetting move even at u64::MAX. Retain exact normal-position search/evaluation/time-management behavior.
5. Position::fen exposes the actual counter. Position::board intentionally exposes Cozy's bounded internal rule-50 counter; document that distinction. No direct Board counter should be advertised as the original FEN metadata above100.

## Gates

Full unchanged default/frozen1072 comparisons, strict rustfmt/Clippy and existing feature tests. New default/full-stack UCI tests: partial invalid history; active-worker rejection; no stale depth info; valid-position/newgame recovery; hash/readiness do not recover; legal high-clock mate; legal high-clock nonterminal fallback; invalid boards/overflow remain rejected. New Position tests: roundtrip, clock bounds, quiet/reset/castle, clone/undo, overflow transactionality and pawn reset.

Do not silently change root claim-draw strategy (Claude F3-2), root search, evaluation, TT semantics or time budgets. Accepting counters150+ does not implement the full automatic75-move/fivefold rules. Keep those policies separate and explicit.

This file is a plan, not evidence of a passing implementation. Source/result SHA and hosted outcomes will be recorded after verification.
