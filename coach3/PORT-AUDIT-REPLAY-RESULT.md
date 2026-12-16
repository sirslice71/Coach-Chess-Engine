# External Port Audit Replay Result

Date:2026-12-16. Source0b6ed36c3e82ca6abe3eaf99746ac8ac2f9f413a.
[Run49868195533](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49868195533)
passed;artifact17032753517. Released source remains efc9907e55ab2f4550b71d1cc767c6eb3c0932dd.
[Durable report](evidence/port-audit-replay-20261216.json).

## Reproduced

6 prior Python validator+5 audit tests and10 Node exporter/isolation tests
passed. The original56 reference rows were revalidated independently.
167 external rows passed independent legal initial/history/final position,
complete legal move set,material/PST/phase/rounding/category/scale checks.
154 default rows=112 Muse cases+42 Claude bases/flips;13 rollback rows cover
all6 single-off switches in7 separate serial default/rollback processes.
Each rollback changed actual evaluation terms compared with its default.
The declared illegal nonmover-in-check fixture was rejected BEFORE Coach2.

47 directly supported Claude evaluation/passers/repetition observations and
6 Muse totals quoted in its summary matched exactly.9/77 colour pairs have
nonzero total sums,including the previously missing large witnesses:
same-rank passed-pawn -71cp,edge attack+40cp,passed-advance+67cp.
The relevant-EP control's colour flip also exposes a -55cp evaluation delta.
These are compatibility observations,not corrected-mode outputs or strength.

## Limits And Pending Work

10 supplied fields remain explicitly pending:patched integer-truncation
variant,root/mate/depth/bound observations,and the unsafe Coach2 acceptance/
king-capture observation on intentionally illegal input. We did not feed
the illegal fixture to Coach2 merely to reproduce its defect.
This is regeneration from Muse's125 input cases,NOT a complete original112-row
all-values/byte comparison. Counts/overlapping corpora are not independent samples.
No Rust build/search/game,default or release change in this audit-only job.
The protected-source guard pins fully verified Rustc7c16d69 and rejects
runtime/Cargo changes under this marker.

The earlier Rust run49860986281 already passed explicit key-identity tests
pinned_en_passant_is_illegal_and_not_a_repetition_difference and
repetition_distinguishes_only_relevant_en_passant. Thus Claude's description
of the Rust EP predicate as merely pseudo-legal is contradicted for that
covered pinned case. A full repeated-history sentinel is still useful.
Root-mate-at-halfmove100 is covered;the supplied IN-TREE mate case remains
the next explicit search gate. Keep normative rules separate from flawed
released-score compatibility.

## Next

Add the independent in-tree mate and full-history EP/repetition/dead-material/
invalid-input gates to Rust,then continue remaining evaluation categories.
Keep compatibility semantics explicit;no automatic correction/default promotion.
