# Coach 2.0.0 Successor Baseline

Date: 2026-12-16. User direction: use Coach 2.0 as the base to improve for 3.0.
This supersedes the bootstrap-first feature roadmap,not its historical evidence.

## Frozen Reference

Coach 2.0.0 source: efc9907e55ab2f4550b71d1cc767c6eb3c0932dd,
branch coach-2.0,tag v2.0.0.
Release: https://github.com/sirslice71/Coach-Chess-Engine/releases/tag/v2.0.0
Release verification run49849832774:452 passed,0 failed,70 existing skipped;
both Windows and extracted standalone Node packages passed UCI/version,
legal start-position move and clean quit checks. Skips are not claimed covered.
No main/Muse/source/tag rewrite is needed for Coach3 development.

Coach3 remains an independent native Rust/bitboard successor in coach3/.
Using Coach2 as base means its accepted chess behavior,correctness cases,
evaluation/search/time-management features and playing strength become the
functional reference. It does NOT mean replacing Rust with JavaScript or
pretending those features are already ported. Preserve MIT provenance.
Do not replace the repository-root1.0.1 snapshot on the Coach3 branch by
merging/rebasing Coach2: use the exact pinned reference separately.

## Current Gap

Rust3 has a tested legal bitboard/UCI foundation and useful opt-in speed
work,but is not yet a behaviorally complete Coach2 port.
Its small evaluation and deliberately limited search/clock manager do not
inherit Coach2's tuned evaluation,LMR,null move,SEE pruning,singular extensions,
mate-aware root verification,or stability/plateau clock policy automatically.
No direct Coach3-v-Coach2 match or relative Elo estimate exists.

Recent king-ordering smoke:12 wins,15 losses,5 draws/32 (45.3125%),
not an improvement demonstration despite encouraging fixed-depth timings.
Leave it experimental; no default promotion or identical reroll.

## Next Work Order

1. Inventory actual Coach2 source,defaults/options,state and sentinel tests.
   Record dependencies and exact semantics,not just changelog feature labels.
2. Establish a frozen Coach2 reference runner and export deterministic positions,
   eval components,raw scores,legal root/PVs and clock/lifecycle observations.
   Keep history/castling rights,rounding/sign/mate conventions explicit.
3. Port the tuned evaluation and necessary state first,behind an isolated
   research configuration. Require term-by-term parity,colour symmetry,
   phase/rounding,castling-history,passed-pawn stopper/minor/trapped-rook gates.
   Document intentional representation adaptations rather than waive errors.
4. Carry forward accepted search and time-management behavior in measured
   dependency order,with selectivity toggles,zugzwang/mate/root-restriction,
   interruption/last-completed-result/TT/draw-rights/lifecycle tests.
   Do not demand identical trees across languages/representations;
   use independent score/root and correctness oracles where appropriate.
5. Compare the intended full Rust candidate against released Coach2 using
   paired independent starts and fixed settings. Test both fixed-movetime
   and a genuine clock control before any successor/strength claim.
   Depth/NPS against a simpler Rust baseline is not an acceptance criterion.

The first checkpoint is faithful Coach2 reference coverage and evaluation
parity,not another unrelated bootstrap-only optimization. Retain old frozen
Rust exact gates as regression evidence; they are not the new strength target.
No version bump,release/default promotion,local work or changes to Coach2/Muse
without separate authorization.
