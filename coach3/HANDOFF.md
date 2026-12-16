# Coach3: Start Here For A Takeover

Snapshot date: 2026-12-16. This file is a handoff, not automatic authorization for concurrent writers.
Repository: sirslice71/Coach-Chess-Engine. Work branch: codex/coach-3.0. Rust project: coach3/.
Author identity: Sir Slice (USA). Development version:3.0.0-dev.1; not a released/rated Coach2 successor yet.

## First Five Minutes

1. Confirm Craig has activated the takeover and Codex is no longer writing. Do not start a second Rust implementation on the same branch while Codex is active. Muse owns separate Coach2 reference work, not this Rust branch.
2. Fetch/read the actual remote branch head and its recent commits; this snapshot can become stale. Read this file, [portable full goal](CLAUDE-IMPLEMENTATION-GOAL.md), [working goal](CONTINUOUS-GOAL.md), [baseline](COACH2-SUCCESSOR-BASELINE.md) and latest [ledger](IMPROVEMENT-LEDGER.md).
3. Inspect the workflow for the newest source commit. Poll the existing run if live; do not restart just because observation timed out. A documentation-only commit may be newer than the source being tested. Verify the exact tested SHA.
4. Resolve any pending/failing gates honestly before progressing. Do not refresh snapshots, relax thresholds, waive failures or silently promote defaults.
5. Continue the next evidence-backed port task; record actual source SHA, run/job/artifact IDs, results, limitations and next action here and in the ledger.

## Current Verified Checkpoint

Last fully verified source:3528392e9da2009efdd0b093e314bd5c2e31f38b.
Run49881220959, job153717043590, artifact17041089077:SUCCESS.
1170 Rust test executions;1072 exact frozen depth/nodes/score/bestmove/PV comparisons;strict formatting/Clippy/default/frozen/feature gates.
Isolated coach2-eval feature remains defaultOFF and is not called by playing search.
Verified210 default positions x16 component fields,210 scaling rows,1921JS signed-round cases;retained56x8 material/phase/PST rows,768 table entries,1921symmetric-round cases.
Six new mate/EP/repetition/input/dead-material boundaries passed in default and optimized contexts.
See [component result](COACH2-COMPONENTS-RESULT.md) and evidence/coach2-components-20261216.json.
Evidence/review documentation commit:78b7ed496b139744c7ca38f073dbd076db47f610.

## Latest Completed Work: UCI Position Safety

Candidate source:ce10692d48c5bc929723c1220e3ae965a73187fb.
First run49880288410/job153713733944 FAILED STRICT FORMATTING before runtime tests. Failure retained; no chess correctness conclusion follows.
Replacement formatted source:3528392e9da2009efdd0b093e314bd5c2e31f38b. Full run49881220959/job153717043590 completed SUCCESS. No workflow is live at this checkpoint. This documentation-only commit is newer than the tested source;do not treat that as a missing source run.
Safety fix verified;see UCI-POSITION-SAFETY-RESULT.md.

Changed behavior:
- Rejected position marks session unusable after joining the old worker. go returns diagnostic+bestmove0000 until a valid position or ucinewgame. d does not falsely present stale board as current. isready/stop/hash options cannot recover invalid state.
- Position wrapper preserves actualu64 FEN halfmove metadata above100 while Cozy0.3.4's internal counter stays capped100. Invalid board fields and counter overflow remain rejected.
- Metadata tracks quiet/pawn/capture/castle,clone/undo,checked reversible overflow and resetting moves atu64::MAX.

Changed source/tests:src/position.rs,src/uci.rs,tests/uci.rs,new tests/halfmove_metadata.rs. Workflow formatter diagnostics include those files. Search/evaluation/time-budget code is unchanged. Frozen guards were NOT rebaselined.
Plan:[UCI-POSITION-SAFETY-PLAN.md](UCI-POSITION-SAFETY-PLAN.md).
Next action:continue isolated mobility port under COACH2-MOBILITY-PLAN.md. No mobility implementation has been committed at this checkpoint. Keep all remaining HCE/search/clock work in scope.

## Main Port Still To Do

Frozen JavaScript reference:v2.0.0 / efc9907e55ab2f4550b71d1cc767c6eb3c0932dd, branch coach-2.0. Rust is NOT a complete port. Keep the root1.0.1 snapshot on this development branch untouched; do not merge the Coach2 tree over it.

Ported isolated components:material/minor imbalance,phase,tuned PSTs,king pawnshield/default safety/mop-up,staticbishop pair,endgame scaling helper. Remaining opening/rook/outpost/pawn/mobility/tactical evaluation is not yet fully ported. Scaling uses a reference raw-total input in the probe, not a completed Rust HCE total.
Continue remaining HCE terms with component-level independent oracles,then accepted Coach2 search (SEE/LMR/null/pruning/singular/root verification) and clock policy. No Coach3-versus-Coach2 strength comparison exists yet.
A cheap next independent component is mobility:released evaluateMinorPieceMobility/countKnightMobility/countBishopMobility/countSlidingMobility;all four weights4. Knights/bishops count geometric pseudo-legal destinations excluding friendly pieces,WITHOUT enemy-pawn exclusion;rooks/queens additionally exclude enemy-pawn-attacked destinations. Do not accidentally replace this static metric with legal move generation or apply safe mobility to all pieces. Re-read source/dependencies before implementing;no mobility implementation has been committed.

## Collaborator Evidence And Open Issues

[Claude checkpoints2/3](PORT-AUDIT23-DECISIONS.md):31674 independent foundation comparisons reported externally;not our rerun. Pinned-EP criticism withdrawn;existing Rust legal EP identity is correct. F2-2 safety fix above verified. F2-4 exact pending-observation allowlist verified. F3-2 root claim-draw return can miss an available mate:separate intentional search-policy task,not addressed by halfmove metadata. HCE/compact-TT mathematical score range must be proved again after fullport;sample maximum9565 is not a bound.

[Muse lab1 receipt](MUSE-REFERENCE-LAB1-RECEIPT.md):447released+447all3 rows internally checked;NOT independently regenerated in cloud yet. SHA manifests are committed,full new archive/corpora are NOT yet committed. Current cloud regenerated reference coverage remains56original+167external rows. Earlier112Muse+13rollback cases are in reference-inputs/ and their limitations are recorded in PORT-AUDIT-REPLAY-RESULT.md.
New archive provided by Craig:coach3_lab (1).zip,SHA25621512691ac10bf25e1092bcb28648d6c7191861500da4d016dab2326f8df159a. Ask for archive only if needed and unavailable to the new agent;do not invent access or download locations. Two big executable lab patches were NOT applied.

Released compatibility and corrected evaluation must remain separate. Muse's passed_rank/edge_wrap/signed_round/all3 are untested strength candidates. all3 changes61/447 rows,max257cp;exact flip symmetry is not an Elo result. COACH_STOPPER_CAP=0 is the uncapped rollback;COACH_STOPPER_CAP_FRACTION=0 removes the stopper penalty. Do not confuse them.
Slow sentinel classifications are external research,not permission to rebaseline tests. Keep historical exact expectations and new diagnostic policies explicit.

## Research Not To Repeat Or Promote

Old Rust speed improvements are opt-in experiments,not evidence of strength over Coach2. King-ordering smoke12-15-5/45.3125%,packed smoke11-11-10/50%,both reused small opening sets;do not pool/reroll or promote defaults. TT-first opportunity7.76/8.20% missed preregistered10% threshold;do not implement deferred keys or lower threshold. CompactTT saves memory but speed evidence is mixed. Secondarycache/aspiration/pawn-source/short-scratch remain experimental. Details and negative evidence are in the ledger and linked result files.

## Execution And Safety Boundaries

Cloud-only GitHub API+standard hosted Actions. One bounded workflow at a time;seven-day report artifacts,no distributed binaries,paid/larger runners,secrets/billing changes or local tests/builds/matches/Git/bots. Read-only user-attachment ingestion was separately requested;not general local execution permission.
Branch-only coach3/ and .github/workflows/coach3-checks.yml;no main/Coach2/Muse/release/version/default changes without fresh user authorization. No force push. Re-read head and use expected-SHA leases. Do not cancel a live run with a competing source commit. Documentation-only checkpoints can use [skip ci];do not bypass source gates.
Never copy incompatible licensed engine code. cozy-chess0.3.4 supplies MIT bitboards/legal moves;preserve notices.
Read output and distinguish prepared,submitted,tested,accepted. Never claim a job finished because it timed out in your observer.

## Handoff Maintenance Contract

Update this file and the ledger with every substantive code/evidence change and before ending a work turn,especially pending job IDs/failures and exact next action. Keep the full portable goal intact,not narrowed to the current patch. Save all necessary work on the branch;private agent memory is not a deliverable. If usage ends abruptly,Claude starts by revalidating remote source and the saved run,not assuming this note is current.

## Low-Usage Handoff Rule

User-authorized operating rule (2026-12-16), part of this continuous goal:

- While actively executing, read current account limits with get_usage_limits when available about every15minutes, before a substantial new task/workflow, and at major checkpoint boundaries. This is not a background schedule and cannot check while the agent is not executing.
- Prefer the codex entry in rateLimitsByLimitId and its300-minute window. remainingPercent=clamp(100-usedPercent,0,100). Missing/null data means unavailable,not zero. Account usage can include other chats.
- If five-hour remainingPercent is BELOW5, begin handoff immediately. Start no new implementation,build,search,match,large analysis or workflow. Do not wait for an already-running hosted job to finish;save its exact source/run/job and observed status.
- Save only the smallest practical checkpoint:HANDOFF.md+ledger,source/pending state,full-goal link,next safe action and any uncommitted work. Aim to spend at most1 additional percentage point and never deliberately budget more than2. Metering is rounded/shared and future cost cannot be guaranteed;avoid long wrap-up work and prioritize an immediate brief handoff over an exhaustive report.
- Show a prominent chat message headed **CLAUDE HANDOFF NEEDED: LOW CODEX USAGE**, including last-read remaining percentage/reset time when available,branch,handoff link and pending job. Do not put private account identifiers/tokens or usage snapshots in public Git.
- This is explicit conditional user authorization to pause the active goal for low usage. After the minimal handoff and visible notification,call update_goal(status=paused),report the returned status and stop goal work. Do not pause early while above the threshold or autonomously resume later;the user can resume after reset or activate Claude takeover.
- Keep handoff current in advance so abrupt quota exhaustion loses no essential state. If the quota tool is unavailable,report that limitation without inventing usage or claiming the threshold fired.

## User-Authorized Low-Usage Handoff Checkpoint

Codex is handing off under the user's low-usage pause rule. No workflow is running at this checkpoint. Last tested source3528392/run49881220959/job153717043590 remains SUCCESS;durable result/docs checkpoint759b526. No mobility code,draft or new job was started;there are no unpublished source edits to recover. Next action is the isolated mobility port in COACH2-MOBILITY-PLAN.md,with the full successor goal in CLAUDE-IMPLEMENTATION-GOAL.md. User must activate Claude takeover or explicitly resume Codex;do not run both writers concurrently. Revalidate remote head/checks before editing. No private usage snapshot is stored here.
