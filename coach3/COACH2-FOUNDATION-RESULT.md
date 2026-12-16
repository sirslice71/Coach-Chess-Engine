# Coach2 Rust Foundation Result

Date:2026-12-16. Source c7c16d69179e204ebbe2bbaecc41c09379f367bf.
[Run49860986281](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49860986281)
passed;artifact17029219485. [Parity report](evidence/coach2-foundation-20261216.json).

1068 Rust test executions,strict formatting/Clippy/default/feature/compatibility,
frozen production guards and all1072 original exact comparisons passed.
6 exporter tests,6 independent validator tests and3 TSV-reporter sentinels
also passed. Expanded corpus has56 rows:old40 retained plus8 targeted base
cases and flips. Independent legality/material/PST/phase validation passed.
All56x8 Rust foundation fields,768 tuned table values and1921 signed
rounding cases matched the frozen Coach2 reference.3 malformed probe commands
were rejected. Counts are correlated checks,not statistical samples.

This ports plain material differential,minor imbalance corrections,phase
and tuned PST sum-then-taper ONLY. Cargo coach2-eval stays default OFF.
No playing evaluator dispatch,search,clock,TT,version or default change.
No speed/strength claim or match. Remaining evaluation categories are not ported.

Initial setup run49859610022 failed before checkout because its default
working directory did not exist;fixed setup path only.
Run49860281677 failed strict formatting;applied hosted rustfmt output.
No semantic/treatment/host reroll;all failures retained.

Clarify before future per-side material/time work:PieceValue uses King30000,
but Board.whiteMaterial/blackMaterial EXCLUDE kings(start3920 per side).
The current foundation uses only a White-minus-Black differential,where the
two kings cancel. Do not reuse this as a per-side/nonpawn material sum.

Next incorporate the external audit's adversarial cases and explicit
compatibility/correctness oracle policy,then continue full evaluation parity.
