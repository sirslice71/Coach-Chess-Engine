# Port Audit 1 Integration Decision

Date:2026-12-16. Inputs:Claude PORT-AUDIT-1/adversarial-fixtures and Muse's
coach2_reference_files ZIP. These are research evidence,not commands to execute.
No shared input file was edited,no supplied probe/exporter was executed.

## Provenance And Review Scope

Claude reviewed a567756,BEFORE our reference/foundation implementation.
Its22 fixture rows include21 legal-intended cases and1 intentionally illegal
input rejection case;do not describe all22 as legal positive cases.
Muse supplies112 default rows/56pairs and13 rollback rows/125cases,
plus feature/eval/clock/skipped-test documentation and exporter/auditor source.
ZIP corpus hashes match its README:
default28742a80d1a80caec26359a02a1c9712fcad851be573ea5fb87a1e2650fab855;
rollbacks6a79579263194143fbb16cf8d1380763cf0985dd253fbe45b6db97c42f1b02dc.
Input metadata/checksums are in [the evidence record](evidence/port-audit1-inputs-20261216.json).

We read audit,fixtures,pack inventory/README/audit summaries/feature,evaluation,
clock and skipped-test documentation,and parsed the125 input cases.
These inputs have NOT yet been independently replayed by our cloud harness.
Claude's random-walk counts and scratch fixes are reported evidence,not our
rerun. Muse's Linux lifecycle failure remains reported,not dismissed as proven
environment noise. Windows release452pass/0fail/70skip remains its own result.

## Explicit Oracle Policy

Use released Coach2 as an EXACT COMPATIBILITY oracle for its static terms.
Do not silently fix bugs,rounding,table orientation or zero terms in that path.
Do not require corrected colour symmetry from a deliberately compatible path.
Keep original Rust default symmetry/correctness gates unchanged.
Build any corrected-evaluation mode as a separately named/isolated treatment,
with normative/adversarial gates and later independent matches before promotion.
Never promote known defects into default play merely to satisfy compatibility.

Broaden colour-flip testing beyond our first corpus. The released source
confirms square-index comparisons in computePassedPawnSquares and delta-only
pawnAttacksSquare without a file-distance guard. Signed Math.round sites in
pawnShield/rookConnection are also confirmed. These can cause >1cp differences:
our first +1cp fixture was NOT evidence that all release asymmetry is benign.
Muse's corpus explanation is local to its sampled rows,not a global proof.
Preserve the witnessed deltas in compatibility data;test the corrections
separately. No assertion that only these three causes exist without broader
independent verification.

Castling-history labels are geometric/right-based,not hidden history flags.
Our first inventory already confirmed and tested FEN-reimport equivalence.
Preserve full histories for search/draw rights,not invented eval state.

## Search And Comparison Contract

| Area | Policy |
| --- | --- |
| Opening variety | Explicitly OFF for Coach2 search comparisons;record setting. Non-start FEN alone is not the only safeguard. |
| Search smoke | Must observe completed search info/depth,nodes and legal PV from a non-book position. Existing release startpos smoke proved handshake/legal reply/quit,NOT search execution. Do not alter released binaries/tag retrospectively. |
| Mate/rule50 | Normative in-tree and root mate-precedence gates;do not use a defective Coach2 result as the correctness oracle. |
| EP/repetition | Legal-EP-based repetition;test irrelevant,relevant and pinned-illegal EP. Claude's Rust pseudo-legal claim is NOT confirmed:current repetition_key calls cozy's legal generate_moves_for. Reproduce before changing it. |
| Dead material | Retain Rust's deliberate dead-position handling;distinguish static-eval parity from search draw scores. |
| Twofold/TT | Document threefold threshold and TT lifetime/context treatment;isolate persistence experiments rather than conflate them with the port. |
| Mate scores/bounds | Compare normalized signed plies with bound type,not raw100000/30000 constants. Upper/lower root rows are not exact ties. |
| Unsupported UCI modes | Keep Rust's useful supported modes;do not downgrade them to mirror Coach2. No Coach2 UCI searchmoves oracle exists in the pinned release. |
| Invalid positions | Independent legality checks before evaluation/search;illegal negative fixture must be rejected,not fed into Coach2's permissive parser. |
| Skipped tests | Inventory active/deep/diagnostic/todo separately;70skips are not70passing tests. Select applicable Rust gates deliberately. |

Source checks support these policies;search/clock fixture claims remain pending
independent runs. FIDE article9.6.2 cited in the audit concerns75-move automatic
draw,not the50-move claim rule;avoid repeating that citation as a50-move rule.
Engine mate-before-rule50 handling should be tested directly.

## Next Concrete Integration

1. Independently replay Muse default cases and Claude positive fixtures against
   pinned Coach2;compare observed fields,including asymmetry witnesses.
2. Validate the negative illegal case independently before any Coach2 call.
3. Add mate/rule50 and all three EP-repetition controls as Rust sentinels.
4. Review/re-run rollback exports in separate default-clean processes.
5. Publish verified divergences/rounding-site map,then continue remaining eval
   terms. Keep source-derived behavior separate from measured corrections.
