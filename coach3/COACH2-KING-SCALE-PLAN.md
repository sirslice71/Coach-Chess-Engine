# Coach2 Default King/Bishop/Scaling Port And Normative Gates

Prospective protocol:2026-12-16. Released source efc9907e55ab2f4550b71d1cc767c6eb3c0932dd.
Isolated coach2-eval feature remains OFF by default. No playing evaluator,
search,TT,clock,version or source2 change. These are partial components,
not a complete evaluator or accepted playing candidate.

Port default king category:geometric castled-zero legacy field,pawn shield,
zero-weight safety fast path,and lone-king mop-up. Preserve signed JS
Math.round for shield,including known1cp asymmetry. Separate taper_js from
taper_symmetric. Mop-up requires a bare opponent and a strong-side rook/queen.
Port bishop-pair magnitude45MG/54EG (same-colour promoted pair still counts).
Port scale chooser on the FULL supplied raw total,including KNN/no-pawn/
wrong-bishop/opposite-bishop+queen semantics and truncation toward zero.
Do not infer a complete score by summing only currently ported components.

Clarify per-side Board material:King contributes0;PieceValue King30000 is a
different lookup,not the clock/material counter. Export both material counts
and retain existing White-minus-Black results. Initial counts3920each.

Keep old56x8 foundation fields,768 table cells and1921 symmetric round tests.
Add16 component fields on210 default rows(56original+154external,overlapping
samples),210 scale/full-scaled-total checks,1921 signed JS-round cases.
All external167rows(including13rollbacks) independently revalidated,then
default-only154 selected explicitly for default Rust component parity.
Rollback outputs are not falsely compared to unimplemented Rust settings.

Normative Rust sentinels:in-tree mate at halfmove100 with three specified
mating roots,depth1/3 and cold/warm TT;irrelevant/relevant/pinned-illegal EP
FULL repetition histories and undo;dead same-colour bishops despite released
static bonus;illegal nonmover-in-check input rejection.
These preserve correct Rust behavior rather than copy defective reference
search scores. Run default plus optimized PVS/history/source/packed paths.

Full relevant default/new-feature release tests,strict Clippy/format,
original1072 exact/frozen/profile/default/A/A gates. Build probe before
full timing pipeline and freeze it;no post-timing build or match.
All parity failures block checkpoint,no waived/rebaselined tests.
Continue remaining opening/rook/mobility/pawn/tactical terms afterward.
