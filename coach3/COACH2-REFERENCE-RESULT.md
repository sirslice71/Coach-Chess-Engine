# Coach2 Reference Checkpoint Result

Date:2026-12-16. Source d9d440ce35efbdd4f9a30b27b16c78ec462238b4.
[Run49857491100](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49857491100)
passed,artifact17026184143 (7-day reference JSON/JSONL).
[Durable summary](evidence/coach2-reference-20261216.json).

6 exporter tests,6 independent validator tests,29 unchanged released evaluation
tests passed. The released incremental evaluator test checked18474 positions.
40 reference rows/20 colour-flipped pairs all passed legal-history/FEN/move-set,
independent material/PST/phase/taper reconstruction,cold/warm numeric/object,
state preservation,recompute and FEN-reimport gates. Source clean/pinned,
defaults unmodified,no searches/games/Rust builds.
Initial failure was missing pieceSquares in a synthetic validator fixture;
fixed test data only. No gate waived.

The stopper colour pair reproduces the documented total sum+1cp.
Component export isolates that discrepancy to king.pawnShield.
Do not silently use Rust half-away rounding in place of the released rounding
everywhere;faithful parity and any later symmetry fix remain separate changes.
Castling-history labels are geometric/right-based in released eval,not a hidden
move-history flag. Full histories remain necessary for search/draw tests.

This establishes the first reference-data contract,NOT a complete Coach2
evaluation port or exhaustive feature coverage. Broaden fixtures as terms are
ported. No match or relative strength conclusion.

Next:port material,phase and tuned PST/sum-then-taper foundation in an isolated
Rust evaluation module,using generated frozen-reference data. Preserve old
default search/eval and all prior gates;then extend term by term toward the full
released evaluator before testing successor strength.
