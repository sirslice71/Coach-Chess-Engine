# Frozen Coach2 Evaluation Reference

Date:2026-12-16. Reference efc9907e55ab2f4550b71d1cc767c6eb3c0932dd/v2.0.0.
First port checkpoint,not a Rust evaluation port or strength claim.

## Source Inventory

Evaluation.evaluateTotal(search hot path) and evaluate(detailed object) use
the same category summation order: material,opening,position,king,pawns,
mobility,tactics,then endgame scale. Both are White-relative,not side-to-move.
Material100/300/310/500/900,king30000;valid opposing kings cancel.
Full component output and tuned constants/PST arrays are exported unchanged.
Rust bootstrap values differ;do not reuse them accidentally.

PSTs use a8=0 indexing,White pawns direct/other White pieces rank-mirrored,
Black the inverse with negative contribution. Sum MG/EG first,then taperSym
once using clamped phase(4Q+2R+B+N). taperSym rounds half-away-from-zero;
other helpers still use JavaScript Math.round (negative ties differ).
Endgame scale truncates toward zero at0/8/32/48/64 selected by favored side.
Do not replace these conventions with Rust integer division indiscriminately.
Old per-piece diagnostic PST loop is NOT the numeric evaluator's oracle.

Correction to initial planning: the released castling-history LABELS are
position/right heuristics in evaluation.js,isCastled/castlingAbortedValue/
castling urgency. They do not read moveHistory or a hidden castled flag.
Keep full legal history for search/draw rights,but do not invent extra
evaluation state in the port. Verify FEN-reimport evaluation equality.

King-safety attack/exposure scalars default0;the function explicitly returns0.
Pawn shield and lone-king mop-up remain separate,so do not delete the whole
king category. Known stopper fixture has <=1cp whole-score colour bias
documented by the released test;record all component asymmetries rather than
silently fixing the reference. Exact Rust parity and later symmetry fixes
are separate gates.

## Prospective Reference Export

40 rows:20 fixed source/special-rule/endgame fixtures and colour-rank flips.
Includes legal castling,repetition,EP and capture-underpromotion histories;
stopper cap,minor imbalance,wrong-bishop draws,defender pawn,two knights,
opposite bishops,promoted phase saturation and rook/mop-up endgames.

No search,match,Rust build,default/source modification or tuning.
Require exact source SHA/clean checkout/no COACH_ overrides.
For each row:legal replay;numeric/object/cold/warm parity;core board state
unchanged;incremental PST/phase equal full recomputation;FEN-reimport parity.
Retain category totals,all numeric leaves,raw total,final scale,phase/sums,
legal moves and initialFEN/fullhistory/finalFEN provenance.
Parameters/source checksums emitted separately.

Independent chess1.11.2 validation must agree on all legal sets/history/FENs,
material,phase,and PST sum/indexing/half-away aggregate taper arithmetic.
Pure sentinels reject corrupt records/nonfinite values,illegal moves,wrong
paths/overrides/provenance and damaged arithmetic. Frozen released evaluation
regressions also run unchanged. Any failure blocks the checkpoint,no waivers.

Reference-only workflow guard permits only named new reference scripts/tests,
workflow and Coach3docs/evidence since fully tested7c7b317...source.
Changes to Rust/Cargo/existing runtime tooling cannot use this marker to skip CI.
One standard25min job,read-only credentials,7-day JSON/JSONL reports only.
No Coach2/Muse/main/release/version/local changes.

Next:inspect verified reference output,broaden feature coverage and derive
Rust evaluation modules plus parity tests. Not a substitute for the full goal.
