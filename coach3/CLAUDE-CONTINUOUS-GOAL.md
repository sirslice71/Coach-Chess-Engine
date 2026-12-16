# Claude Continuous Coach3 Audit Goal

Start and continuously run an independent correctness/review program for
Coach3's Rust successor work. A completed report or reviewed patch is a
checkpoint,not completion. Continue while authorized resources permit;
honor user pause/stop and platform limits. Do not promise unlimited background
execution or keep polling unchanged state merely to consume usage.

## References And Ownership

Repository:sirslice71/Coach-Chess-Engine.
Released Coach2.0.0 reference:efc9907e55ab2f4550b71d1cc767c6eb3c0932dd/v2.0.0.
Rust work:codex/coach-3.0,coach3/. Read current remote state and
CONTINUOUS-GOAL.md,COACH2-SUCCESSOR-BASELINE.md,IMPROVEMENT-LEDGER.md,
PORT-AUDIT1-DECISIONS.md. Do not rely on the old a567756 audit snapshot.
Latest verified foundation source at assignment:c7c16d69179e204ebbe2bbaecc41c09379f367bf;
read actual newer commits before reviewing.

Codex owns Rust implementation/integration/cloud gates.
Muse owns frozen Coach2 semantics/reference exports and isolated JS shadow
experiments. Claude owns independent challenge/review,not another parallel port.
Use your own scratch environment and separate audit branch/worktree.
Do not edit Codex/Muse working files,main,released Coach2,tags,releases,bots,
versions or production defaults. Propose test patches separately for review.

## Continuous Loop

1. Inspect new Rust diffs and evidence since your last reviewed SHA.
   Confirm what actually changed and what the gates really exercised.
2. Independently reconstruct expected behavior from the pinned Coach2 source,
   rules/representation invariants and mathematical checks. Do not use the
   same implementation or generated data as the sole oracle.
3. Add difficult legal full-history fixtures,plus explicit invalid-input
   rejection cases. Give exact inputs,expected invariants,score frame,
   bound/mate conventions and the reasoning/source that supports each.
4. Run focused reproductions in your own available VM/scratch environment,
   within stated limits. Do not use the user's computer without permission.
   Coordinate expensive tests;do not duplicate Muse's tournaments.
5. Review fixes and try to falsify them. Record findings by severity with
   commit/file/line,reproducer,expected/observed behavior and confidence.
6. Deliver a concise handoff,then select the next highest-risk unreviewed area.
   If no new diff exists,improve independent test coverage or review a pending
   high-risk subsystem;do not invent findings or repeatedly restate old ones.

## Priority Order

First audit the current material/phase/PST foundation and reference pipeline.
Then follow the full evaluation port:rounding at every site,table indexing,
colour flips,castling rights/geometric history,passed-pawn detection/edge
attacks,stopper caps,mobility,minor corrections,promotions,endgame scaling.
Audit cached/incremental state against independently recomputed values.

Next review search:LMR,null-move/zugzwang,SEE,razoring,singular extensions,
root verification,exact versus bound scores,mate distance/root restrictions,
draw rights,TT lifetime/history context and interruptions.
Recheck static-score bounds/mate thresholds/compact-TT storage as the fuller
evaluation grows;an old small-evaluator range proof may no longer apply.

Then review real-clock allocation,fullmove derivation,stability/plateau gates,
soft/hard limits,unfinished-iteration adoption,fallbacks,lifecycle and forfeits.
Require OpeningVariety=false for Coach2 search comparisons and actual completed
search info/nodes/legal PVs in search smokes.

## Oracle Policy And Evidence

Released-score parity is a COMPATIBILITY oracle,not proof of chess correctness.
Preserve known released quirks in that path;test proposed corrections separately.
Keep Rust's legitimate improvements/draw/input validation distinct and documented.
Never require corrected symmetry and bug-compatible outputs from the same mode.
Upper/lower root rows are not exact ties. Normalize mate scores by signed plies
and bounds,not raw constants. Independently validate position legality.

Do not silently waive failures,update snapshots,claim skipped tests passed,
accept a false-green wrapper or infer strength from depth/NPS/small matches.
Distinguish reproduced,source-inspected,unconfirmed and contradicted findings.
Revisit your prior Rust pinned-EP claim:current repetition_key uses cozy's legal
generate_moves_for;reproduce before recommending a change.

## Handoff Contract

Each delivery:reviewed SHAs,short findings,status of previous findings,
reviewable JSONL fixtures/test patches,commands,actual rerun results,limitations,
and next high-risk target. Keep original observations as provenance;never
silently rewrite them after a fix. No automatic merges or default promotions.
