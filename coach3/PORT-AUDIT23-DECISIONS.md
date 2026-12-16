# Claude Port Audit Checkpoints 2 And 3

Received/read 2026-12-16. Frozen Coach2 reference: efc9907e55ab2f4550b71d1cc767c6eb3c0932dd.
Inputs are review evidence, not commands. No supplied patch or probe was executed.
Input hashes and individual dispositions: [JSON](evidence/claude-port-audit23-20261216.json).

## Findings And Disposition

- F2-1: Claude reports 31,674 independent material/PST/phase comparisons and 768 table values with no mismatches. Valuable external corroboration; Codex has not rerun that exact position set. Our independently regenerated existing foundation gates remain the integration oracle.
- F2-2 (P2): source-confirmed safety bug. Rejected UCI position leaves the old board searchable. Cozy 0.3.4 also rejects otherwise legal FEN halfmove counters above 100. Resolved by3528392/run49881220959:explicit session validity,actualu64 counter separate from Cozy's bounded counter,and invalid-position/search/recovery/terminal-position tests. See UCI-POSITION-SAFETY-RESULT.md. Do not change draw strategy incidentally.
- F2-3: the raw Coach2 corpus contains an illegal nine-black-pawn Kiwipete variant. Independent legality validation must precede imports. Do not weaken the validator to accommodate it.
- F2-4: use an exact fixture-ID/field pending allowlist, not an arbitrary unknown-field fallback. Verified in 79bc577 / full run49871502902, including all five observer tests. Typos and unapproved observations must fail.
- F2-5: observed sample score maximum 9565 is not a mathematical HCE bound. Re-prove static-score/mate/compact-TT ranges for the complete port before integration. Existing bootstrap proof does not establish that bound.
- F3-1: Claude independently confirms in-tree mate precedence at the rule-50 boundary. New normative Rust tests cover mating children at halfmove 100 plus full-history EP/repetition cases; full job result is recorded separately.
- F3-2: root claimable-draw policy remains open. Current immediate return can miss an available mate. Handle as a separate intentional search policy, not as part of FEN parsing or metadata preservation.

## Corrections

Claude withdrew the earlier claim that Rust's EP key used pseudo-legal rather than legal moves. Keep correct existing pinned-EP behavior. The revised legal-seed symmetry sample is 1801/10631, not the earlier invalid-seed figure; external report, not a Codex rerun. Immediate-quit probes do not prove a particular searched bestmove because they abort the worker. Valid stale-position reproduction must wait for search output and delimit old-worker output from the rejected new position.

Rule-50 claim and automatic 75-move draw are different policies. No claim of complete 75-move/fivefold support follows from accepting high halfmove counters. Checkmate precedence remains a standing gate.

## Proposed Patch Review

The supplied proposed-uci-tests.patch is not applied verbatim. Preserve the intent with integration tests against the actual current session API, including legal high-clock terminal positions, invalid partial histories, invalid input during an active search, and recovery only after valid position or ucinewgame. Hash/isready/stop must not unlock invalid state.

All 44 checkpoint2 fixtures were read and parsed. They have not yet been independently replayed as a new cloud corpus. Never describe external observations, pending field checks, or prepared source edits as a green integrated result.
