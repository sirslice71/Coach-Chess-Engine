# Coach2 Rust Evaluation Foundation Port

Prospective protocol,2026-12-16. Reference efc9907e55ab2f4550b71d1cc767c6eb3c0932dd.
First Rust foundation,not full evaluator/search/clock parity or a strength claim.

Isolated Cargo feature coach2-eval(default OFF),new module and explicit native
coach2-eval-lab probe. No search/position evaluator dispatch,TT,clock,version,
default features or released Coach2 source changes.
Carry material100/300/310/500/900/30000,phase4Q+2R+B+N capped24,12 tuned
PST arrays(a8-indexed source versus a1-indexed cozy squares),signed sum-then-
taper half-away rounding,and released-default minor imbalance corrections:
200MG/20EG per two-minors-for-rook unit,100MG/20EG for exactly one minor
compensated by1..2pawns with equal rooks/queens and queens present.
Positive correction magnitudes rounded before signed units,as in source.
Preserve other released rounding quirks later;do not fix pawnShield bias here.
Tables are parameter data from the same MIT Coach release,not external
engine implementation;source SHA/index conventions retained in module.

Preserve all40 reference rows and add8 targeted base cases with flips:
minor-for-one/two/three pawns,no queens,unequal rooks,multiple minors,
no pawn compensation,and startpos with Black to move. New fixed inventory56
rows/28pairs. This explicitly broadens the earlier40-row contract.
Default/source/cold/warm/recompute/reimport gates remain,independent legal/
material/PST/phase checks and previous fixtures retained.

New strict TSV driver checks all56 rows x8 foundation fields,all768 table
values and1921 signed numerator-rounding cases,plus invalid CLI rejection.
Pure sentinels must reject malformed TSV,wrong counts/headers/nonintegers
and any changed foundation field. Probe binaries frozen before original
full pipeline,not built during/after timings;no eval-speed or strength claim.

Full default and new-feature release suites,strict Clippy including feature
compatibility,original1072 exact/strict/frozen/profile/default/A/A checks.
No match:partial evaluation must not be used as a playing candidate.
Keep new module out of default dispatch. Failed gates block this checkpoint.

Next continue porting every remaining evaluation category with independent
reference fields;do not stop the continuous successor objective at foundation.
