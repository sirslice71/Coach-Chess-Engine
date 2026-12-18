# Coach3: Current Scoped Checkpoint

## Current G2 Pack Checkpoint - 2026-12-18

Branch: codex/coach3.2-g2 only. Frozen control RC: dca6839392a6521b7975cacc4c9b3629dd5a624d (pawn correction and KingSafety ON). Only G2 medium is added, OFF by default; candidate binary enables it. No default or protected-branch changes.

Sir explicitly approved the current 37 search / 815 clock / 280 virtual-clock / 327 UCI-command / RC57 gate. Older Muse 110/16/18 fixtures are NOT required for this pack; Sir reports validation in Muse report 20 and Muse will rerun them if this becomes a 3.2 candidate.

Fresh proof [50354700170](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50354700170), source 545db6fa1d36891ea8649f842df57504d98b80e1: feature-OFF, KS-ON vs unmodified RC dca6839, all five complete outputs byte-identical. Explicit bestmove/score/nodes/PV paired comparisons: 37 search rows and RC57, zero differences. Guard absent from compiled feature list; pawn correction and KS present in both. Full unfiltered tests [50338989776](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50338989776): 215 off / 219 on / 209 plain parity; fmt and Clippy green.

**Use final artifact [coach32-g2-10s-pack](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50355775234/artifacts/17254025563)** from green [50355775234](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50355775234), packaging source 44bc2dae2ee3630f736d5e02bec634c9a251153d. It supersedes the old held ZIP and its obsolete missing-Muse gate. Inner ZIP SHA-256: f46570427edc247e19d42d2e3e8808dcd352372ead251af97b9fd46d029d3c11.

Extract into a fresh folder. Run RUN_G32_G2_PACK_10s.cmd only after Sir's KS 60+0.6 PASS. 1,500 games / 750 colour-reversed opening pairs, 10+0.1, Hash16, concurrency18 like KS, fastchess and the pinned 8moves_v3 book reused from the PC. Both engines PGO x86-64-v3, KingSafety=true, TimeManagerV2=false, OpeningVariety=false. Launcher retains KS60PASS confirmation, engine/book hashes, resume and pentanomial output. Expected 30-90 minutes, hardware-dependent. Candidate acceptance: >50% pass; 48-50% one retest; <48% reject.

Existing smoke [50341651910](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50341651910): 20 games at 10+0.1, concurrency4, 10 paired starts; candidate **7 wins / 3 draws / 10 losses (42.5%)**, zero time losses/crashes/illegal moves. Legal replay and pairing passed. Startup/completion evidence only, not strength acceptance. Final packaging verified the same engine hashes; no rebuild, smoke reroll or real 1,500-game run.

No tag/release/merge. Do not touch main, codex/coach-3.0, v3.0.0, frozen RC or release-prep. The verified 3.1 kit is unchanged and remains on HOLD. Historical instructions below do not authorize continuous work.


## Historical Handoff (Superseded Where In Conflict)

# Coach3: Start Here For A Takeover

## Current G2 Experiment Branch - HOLD

This is codex/coach3.2-g2, NOT the frozen RC or release-prep branch. Base dca6839392a6521b7975cacc4c9b3629dd5a624d. See G2-ON-RC-HANDOFF.md and results/g2-on-rc/REPORT.md.

Only G2 medium is added, off by default. Full tests 215 off / 219 on / 209 plain parity passed. Current RC pack output is byte-identical with the feature off: 37 search / 815 clock / 280 virtual clock / 327 UCI commands plus RC57 at requested depth10. Exact counts and any unresolved older shorthand are documented, not relabelled.

Pack CI 50341651910 is green. Artifact coach32-g2-pack contains the two PGO v3 engines and held 1500-game scripts (10+0.1 and60+0.6; Hash16, concurrency18 like KS). Exactly 20 CI smoke games ran: candidate 7 wins, 3 draws, 10 losses; no time losses/crashes/illegal moves. This is NOT a strength acceptance result.

Do not start a real pack until Sir's KS60 passes. Do not change RC/main/codex/coach-3.0/v3.0.0 or create a tag/release/merge. Do not resume the historical continuous goal below. The separate release-prep branch contains no G2.

## Current Branch Override - 2026-12-18

This is **codex/coach3.1-rc**, a scoped release-candidate HOLD branch from c9578b6a66c74c3d269db01d9be2b978589b0379, not authorization to continue work on codex/coach-3.0. The historical instructions below are retained only as prior-project context.

Default: released pawn correction + original bbfcf84 king safety ON. TimeManagerV2 OFF; OpeningVariety unchanged. No NPH, no G2. Full suites pass: default 215 / pawn-only 209 / plain-parity 209 / bare 146. No numerical snapshot refreshes. Exact original KS pack parity at requested depth 10: 37 corpus + 20 STS rows, identical moves/scores/nodes/PVs, with additional ordinary/PGO and explicit-off checks.

Verified engine source 218fe81a824c5afd5afe1f7da41641503592d691. Full tests CI 50322041341; Windows verify + PGO CI 50323048650. See [RC report](results/rc/REPORT.md), [raw summary](results/rc/summary.json), [snapshot changes](results/rc/SNAPSHOT-CHANGES.md) and [draft notes](Coach-3.1.0-release-notes-DRAFT.md).

HOLD: require KS 60+0.6 PASS plus Sir's explicit tag authorization. No tags, release, protected-branch changes or version promotion. Do not launch matches, resume continuous improvement, merge experiments or treat STS as an acceptance gate. Version metadata remains at base 3.0.0 pending authorized release preparation.

Snapshot date: 2026-12-16. This file is a handoff, not automatic authorization for concurrent writers.
Repository: sirslice71/Coach-Chess-Engine. Work branch: codex/coach-3.0. Rust project: coach3/.
Author identity: Sir Slice (USA). Development version:3.0.0-dev.1; not a released/rated Coach2 successor yet.

## First Five Minutes

1. Confirm Craig has activated the takeover and Codex is no longer writing. Do not start a second Rust implementation on the same branch while Codex is active. Muse owns separate Coach2 reference work, not this Rust branch.
2. Fetch/read the actual remote branch head and its recent commits; this snapshot can become stale. Read this file, [portable full goal](CLAUDE-IMPLEMENTATION-GOAL.md), [working goal](CONTINUOUS-GOAL.md), [baseline](COACH2-SUCCESSOR-BASELINE.md) and latest [ledger](IMPROVEMENT-LEDGER.md).
3. Inspect the workflow for the newest source commit. Poll the existing run if live; do not restart just because observation timed out. A documentation-only commit may be newer than the source being tested. Verify the exact tested SHA.
4. Resolve any pending/failing gates honestly before progressing. Do not refresh snapshots, relax thresholds, waive failures or silently promote defaults.
5. Continue the next evidence-backed port task; record actual source SHA, run/job/artifact IDs, results, limitations and next action here and in the ledger.

## Version Plan (user decision 2026-12-17)

Coach 3.0 = the hand-written engine, finished after the time-management pack, then tagged and frozen (tag name and contents need the user's go-ahead first). Coach 4.0 = NNUE on its own branch from 3.0, tested against 3.0. See [NNUE-ROADMAP.md](NNUE-ROADMAP.md).

## Current Verified Checkpoint

Last fully verified source:54fd41c (opt-in coach2-uci front end plus the preregistered comparison harness; parent 46e3d01 adds the UCI front end).
Run49935406218: verify job153909479149 SUCCESS (all gates incl. 327-command UCI parity, 0 mismatches), comparison job153926431998 SUCCESS. Artifact 17066502117 (not downloadable here; figures from the job log).
First Coach2-versus-Coach3 comparison done: Coach3 39W/6D/3L, score 0.875 over 48 games at 8+0.08 on 24 held-out paired starts, validation PASS. See COACH2-COMPARISON-RESULT.md. Bounded smoke, not acceptance or promotion.
coach2-search and coach2-eval remain defaultOFF; the default coach3 binary is unchanged.
Previous verified sources:ac6343b run49930805104/job153893527629 (clock policy); d6071e6 run49926223139/job153877656223 (fixed-depth search); b4216fa run49920906484/job153858974387 (full static evaluation).

## Previous Work: Opt-in Coach2 UCI Front End (verified run49935406218)

src/coach2_search/uci.rs plus binary coach2-uci (required-features coach2-search; default coach3 binary untouched) port the released UciSession protocol around the ported search and clock: uci, isready, ucinewgame, setoption (Hash default 256 MB, Move Overhead, Clear Hash, MiddlegameBoost, SoftIterationPct, plateau-gate options, released rejection text), position with fresh table reset, go, quit. Scores are side-to-move; errors print info string then bestmove 0000, except a refused position command (bad or unreachable FEN, illegal move, unsupported form), which prints nothing by the user's 2026-12-17 decision; the next go answers "info string No valid position..." and bestmove 0000 until an accepted position or ucinewgame. Both UCI verifiers apply this as explicit policyRows.
Local evidence:verify_coach2_uci.py PASS on reference-inputs/coach2-uci-script.tsv (327 commands, 316 exact line-for-line, 10 timed shape/legality, 1 option list) against the frozen UciSession with OpeningVariety off. Sentinels:test_coach2_uci.py. Not ported:OpeningVariety/OpeningCaroD5/OpeningWeights (Telemetry was ported later; see the ledger entry "Telemetry Line And Test Clock").

## Previous Work: Coach2 Clock Policy (verified run49930805104)

src/coach2_search/clock.rs ports the time-management part of released js/uci/uciengine.js handleGo at efc9907: game phase and moves-to-go estimate, complexity multiplier (check, mobility, captures, phase, late-opening bonus, low-clock caps, opening throttle with urgency override), low-clock reserve, allocateMoveTime with overhead/safety buffer/floors/caps (fractional at tiny clocks), soft fraction 0.55, hard = alloc-5, scaled plateau gate (40% of game start clock, floor 30 s, cap 90 s, needs increment, min stop max(inc, 0.40 x budget)), single legal move or mate-in-one -> depth 1, go depth, go movetime (hard = movetime-overhead-5), unsupported go forms, fullmove tracking across position moves. ClockSession keeps gameStartClock until ucinewgame. Probe: coach2-search-lab --clock (TSV session,id,fen,moves,go tokens).
Local evidence:0 field mismatches on 1,206 go commands (60 sessions) and on the 815-row CI set against the released UciSession with OpeningVariety off and search stubbed. 3 Rust unit tests pin JS values.
CI gate:scripts/coach2_clock_reference.mjs exports the frozen UciSession plans; verify_coach2_clock.py requires exact equality (1e-6 on derived floats, 1 ms on movetime hard, which JS measures against a live clock) and coverage of every plan kind, gate on/off, mate-in-one, single move, fractional and minimum allocation, in-check. Sentinels:test_coach2_clock.py.
Not ported:OpeningVariety (random opening choice, default ON in 2.0; must be off for comparisons); UCI still does not use this search.

## Previous Work: Isolated Coach2 Search Port (verified)

Opt-in feature coach2-search (implies coach2-eval) in src/coach2_search/: literal port of released search/move ordering/SEE/TT/zobrist at efc9907. Verified run49926223139 (37 CI jobs exact on every field). Local:341 positions exact. Muse lab3 independently found 110/110 exact jobs and reproduced here (see receipt below). Details:[COACH2-SEARCH-PORT-RESULT.md](COACH2-SEARCH-PORT-RESULT.md). Search lab uses 32 MB hash; released UCI default is 256 MB.

## Previous Work: Full Released Static Evaluation (verified)

Rust now computes every released default evaluation category (opening, position, king, pawns, mobility, tactics, endgame scale, total) in isolated src/coach2_eval/full.rs, a literal a8-indexed port of evaluation.js/trappedrook.js/attack.js at efc9907 with the released quirks kept (raw-index passer test, unguarded defender pawn geometry, Math.round/taperSym/trunc rounding). Probe: coach2-eval-lab --full FEN and --full-batch (FENs on stdin): rawTotal plus 46 leaf/total fields.
Local evidence (not CI): 0 mismatches over 47 fields on 20,000 random-playout positions generated from the released JS (4 seeds, endgame scale non-64 in 1467) and on the 56 original reference rows. The 154 audit rows need python-chess, not run locally.
CI gate: verify_coach2_components.py now also compares all 47 full fields per row against the 210 reference rows, requires reference rawTotal to equal the category sum and the released always-zero leaves (pins/forks/discovered/legalMoves) to stay zero. 9 Rust fixture tests pin category totals on positions exercising each new term.
Still not done: playing search does not use this evaluator; no default promotion; no strength claim.

## Previous Work: Coach2 Mobility Port (verified)

Implements released evaluateMinorPieceMobility semantics (efc9907) in isolated coach2-eval feature module. Knights/bishops count geometric pseudo-legal empty+enemy destinations WITHOUT enemy-pawn exclusion. Rooks/queens additionally exclude enemy-pawn-attacked squares. All four default weights=4. Output signed White-minus-Black per piece type.

Changed source:
- src/coach2_eval/terms.rs: Mobility struct,enemy_pawn_attacks helper,mobility() function,10 hand-verified unit tests,8 independent coordinate/ray oracle tests (manual square walking,not cozy-chess attack APIs)
- src/coach2_eval/mod.rs: Export mobility,Mobility and four weight constants
- src/bin/coach2-eval-lab.rs: --mobility probe and 5 mobility columns in --components output
- scripts/verify_coach2_components.py: Compare 5 mobility fields against 210 reference rows
- scripts/test_coach2_components.py: Distinct-value/mutated-field tests for all21 component fields

## Previous Work: UCI Position Safety

Source:3528392e9da2009efdd0b093e314bd5c2e31f38b. Run49881220959 SUCCESS.
Safety fix verified;see UCI-POSITION-SAFETY-RESULT.md.


## Main Port Still To Do

Frozen JavaScript reference:v2.0.0 / efc9907e55ab2f4550b71d1cc767c6eb3c0932dd, branch coach-2.0. Rust is NOT a complete port. Keep the root1.0.1 snapshot on this development branch untouched; do not merge the Coach2 tree over it.

Ported isolated components:material/minor imbalance,phase,tuned PSTs,king pawnshield/default safety/mop-up,staticbishop pair,endgame scaling helper,mobility (verified run49898353181), the full remaining static evaluation (verified run49920906484), the released fixed-depth search in coach2-search (verified run49926223139), the released clock policy (verified run49930805104) and an opt-in UCI front end (verified run49935406218).
Next:goal step 6, profile/mine/rank/patch/test/measure cycles on the Rust port, starting from where it spends time and which games it lost or drew in the comparison. Default promotion of coach2-search needs the user's approval and stronger evidence (longer clocks, more starts). No Coach3-versus-Coach2 evidence beyond the one bounded run exists.

Remaining port work, ordered by the user's 2026-12-17 decisions (see "User Decisions 2026-12-17" in CLAUDE-IMPLEMENTATION-GOAL.md): OpeningVariety is ported (Codex, merged at 431fe99) and the env rollback switches are documented as dropped; reach full parity with Muse's remaining checks (Telemetry rows are now checkable); then, as one measured change, fix the two released draw behaviours. Muse's report 13 (f716d70) found full parity apart from the chosen changes; the draw fixes (Codex's engine change) are now applied with every changed row pinned by name, see the ledger entry "Draw Policy Fixes". Sir approved the 1,500-game all3 PC pack once they pass CI. The refused-position silence is done (see the ledger entry "Refused Positions Are Silent"). No matches until full parity, then the 1,500-game all3 PC pack.

## Collaborator Evidence And Open Issues

[Claude checkpoints2/3](PORT-AUDIT23-DECISIONS.md):31674 independent foundation comparisons reported externally;not our rerun. Pinned-EP criticism withdrawn;existing Rust legal EP identity is correct. F2-2 safety fix above verified. F2-4 exact pending-observation allowlist verified. F3-2 root claim-draw return can miss an available mate:separate intentional search-policy task,not addressed by halfmove metadata. HCE/compact-TT mathematical score range must be proved again after fullport;sample maximum9565 is not a bound.

[Muse lab1 receipt](MUSE-REFERENCE-LAB1-RECEIPT.md):447released+447all3 rows internally checked;NOT independently regenerated in cloud yet. SHA manifests are committed,full new archive/corpora are NOT yet committed. Current cloud regenerated reference coverage remains56original+167external rows. Earlier112Muse+13rollback cases are in reference-inputs/ and their limitations are recorded in PORT-AUDIT-REPLAY-RESULT.md.
New archive provided by Craig:coach3_lab (1).zip,SHA25621512691ac10bf25e1092bcb28648d6c7191861500da4d016dab2326f8df159a. Ask for archive only if needed and unavailable to the new agent;do not invent access or download locations. Two big executable lab patches were NOT applied.

[Muse lab2 receipt](MUSE-REFERENCE-LAB2-RECEIPT.md): search switches, draw-rule and clock notes plus a VM smoke run, archive SHA256 0a4776ed...6c6e. Read only; patch not applied, scripts not run. Its draw/clock findings are inputs for the search and clock steps and must be re-derived from the pinned source before use.

[Muse lab3 receipt](MUSE-REFERENCE-LAB3-RECEIPT.md): independent check of b4216fa/d6071e6. Its 142 evaluation "mismatches" are all FENs Rust's parser refuses as unreachable (no field differences); 110/110 search jobs exact, reproduced here. Open items it raises: FEN acceptance boundary, 256 MB UCI hash default, side-to-move score sign at UCI.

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

## Claude Low-Usage Handoff Back To Codex

User-authorized operating rule (2026-12-16, Craig), part of this continuous goal. It applies to Claude whenever Claude holds this takeover. The Codex rule above is unchanged and still governs Codex.

- Check Claude's own five-hour usage before each substantial step (a new port task, a workflow submission, a large analysis) and at every checkpoint boundary. In a Claude Duet thread the project settings usage line reads "5 hours X% used"; remainingPercent=100-X. In Claude Code, use whatever usage readout that session offers. Missing data means unavailable, not zero; say so instead of guessing. Duet credit can be spent before the plan's five-hour window, so the figure may not move while work runs; the rule still applies.
- If five-hour remainingPercent is BELOW10, begin the handoff immediately. Start no new implementation, build, workflow, search, match or large analysis. Do not wait for a running hosted job; record its source SHA, run/job ID and observed status.
- Write the Codex checkpoint in HANDOFF.md under "Current Verified Checkpoint" and "Latest Completed Work": what was done since the last checkpoint, last fully verified source SHA with its run/job/artifact IDs, any pending run, any uncommitted work (commit it only if it builds and passes local tests, otherwise describe it), and the exact next action. Add a short ledger entry. Commit with [skip ci] and push to codex/coach-3.0 after re-reading the remote head; no force push.
- Post a visible chat message headed **CODEX HANDOFF NEEDED: LOW CLAUDE USAGE** with the branch, HANDOFF.md link, pending run and reset time when known. Do not commit usage figures, account identifiers or tokens.
- Then stop goal work. Codex resumes from HANDOFF.md under its own rules after Craig reactivates it. Claude does not resume by itself unless Craig reactivates the Claude takeover.
- Keep HANDOFF.md current at every checkpoint so an abrupt limit loses no essential state.

## Coach 3.0 Release

The user approved the v3.0.0 tag on 2026-12-18 ("Tag 3.0"). 3.0.0 is the Rust port plus pawn correction history; TimeManagerV2 was rejected at 60+0.6 (48.63%) and stays off. KingSafety, non-pawn correction history (half weight) and ClockUse are 3.1 candidates on their own branches. See RELEASE-3.0-PLAN.md and the ledger.

## Takeover State

Claude takeover active since 2026-12-16 (Codex paused). Last verified source ac18203/run50108583200/job154499128438 (PGO release build, `scripts/build_pgo.py`, PGO v2 binaries pass the strict parity gates; named as the head for Muse and the 1,500-game pack; Muse report 15 PASS with 0 real differences, PGO v3 byte-identical on Muse's VM; the user chose the PGO x86-64-v3 build for the pack, `python scripts/build_pgo.py --cpu x86-64-v3`, binary `target\pgo-use\release\coach2-uci.exe`); before that 13386fe/run50097451578/job154459785726 (draw policy fixes, user decision 3, 41 rows pinned by name; see the ledger); before that a8aae9b/run50084173170/job154412589798 (step 6 cycles 30 and 31, see the ledger); before that a1f24c6/run50078180213/job154391392592 (step 6 cycles 27 and 28); before that 3001f3f/run50071344804/job154367371181 (step 6 cycles 25 and 26); before that 48c7ea4/run50065917637/job154348484498 (step 6 cycles 23 and 24); before that 424c7e3/run50059067416/job154324794515 (step 6 cycles 21 and 22); before that 7fe8bfd/run50054116782/job154307797430 (step 6 cycles 18 to 20); before that 962787b/run50048304911/job154287918504 (step 6 cycle 17); before that b337467/run50042511642/job154268097421 (step 6 cycle 16); before that f716d70/run50034151746/job154239283583 (OpeningVariety merge and refused-position silence, named to Muse as the milestone head); before that 50fefa9/run50020942363/job154193983166 (step 6 cycles 11 to 15, see the ledger); before that 6664bf1/run49992446563/job154099125733 (the Telemetry line and a test-only virtual clock with a 280-row CI gate against frozen 2.0.0, cycle 10 move list reuse, and refusing adjacent kings so the port cannot crash in eval; named to Muse as the next milestone head); before that 9d39e3b/run49986553488/job154079889426 (step 6 cycles 6 to 9; cycle 6 also verified by run49982521013); earlier cd1c915/run49961558094/job153997820754 (step 6 cycle 5 and the refused-FEN UCI fix); comparison source 54fd41c/run49935406218 (UCI front end and first comparison, 39W/6D/3L). Goal step 6 in progress, all transparent (exact parity, defaults unchanged): cycle 1 incremental Zobrist (ab5f181, verified run49945312961/job153943439256), cycles 2 and 3 evaluation attack lookups and allocation-free piece lists (38ed55f, verified run49951200215/job153963278808), cycle 4 capture-only move generation (1224cd0, verified run49956586032/job153981176772), cycle 5 shared pawn maps and presized move buckets, plus a UCI fix so a refused FEN no longer leaves the previous position searchable (cd1c915, verified run49961558094); Muse report 06 and 08 receipts in the ledger; see the ledger entries "Step 6 Cycle 1" and "Step 6 Cycles 2 And 3". Cycle 11, SEE king exposure by magic lookups, verified at d7a21df by run49998415849/job154118554961. Cycle 12, piece-square sums kept move by move, verified at f72f45c by run50003154128/job154134094212. Cycle 13, picker buckets in one list, verified at 0f8ff82 by run50008390092/job154151485214. Cycle 15, passed-pawn lists held inline so an evaluation allocates nothing (2.3% fewer instructions), verified at 50fefa9 by run50020942363/job154193983166. Codex's OpeningVariety port (codex/coach3-opening-variety at 0748551) merged as 431fe99, verified by run50029034400/job154221683335. Then the refused-position silence (user decision 1, explicit policyRows in both UCI verifiers); verified at f716d70 by run50034151746/job154239283583 and named to Muse as the next milestone head. Cycle 16, check test by magic lookups (1.1% fewer instructions), verified at b337467 by run50042511642/job154268097421. Cycle 17, picker classifies each move once (1.6% fewer), verified at 962787b by run50048304911/job154287918504. Cycles 18 to 20 (exchange skips empty slider rays and keeps gains on the stack, 0.7% fewer; hanging pieces from one attack map per side, 2.3% fewer; pawn attack maps from bit shifts, 1.4% fewer) verified at 7fe8bfd by run50054116782/job154307797430. Cycles 21 and 22 (pawn structure counts by bit masks, 0.8% fewer; quiescence tests quiet checks without making the move, 3.9% fewer) verified at 424c7e3 by run50059067416/job154324794515. Cycles 23 and 24 (evaluation reuses the piece counts it already has, 2.4% fewer; quiescence builds only the moves it can use, 2.4% fewer) verified at 48c7ea4 by run50065917637/job154348484498. Last verified source a4b97b6/run50166464897/job154702874574: the time-management pack (artifact coach3-tm2-pack 17173235189); result at 10+0.1: 49.50% over 1,500 games, a near miss, retest at 60+0.6 (see the ledger). King safety experiment on branch claude/coach3-king-safety. Correction history is standard in the match build (scripts/build_pgo.py default; --parity builds the plain port for the gates). Codex's TimeManagerV2 is merged (off by default). The printed line now stops at a rule draw. Pack: coach3-tm2-pack artifact, TIME-MANAGER-PACK.md, scripts/run_pack.ps1.
