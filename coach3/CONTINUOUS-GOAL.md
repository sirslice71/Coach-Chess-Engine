# Continuous Coach 3.0 Goal

Updated: 2026-12-16. This is the current repository working objective.
App goal status is separate; saving this file does not resume a paused app goal.

## Objective

Develop native Rust Coach3 as a faithful,measurably improved successor to released
JavaScript Coach2.0.0. Keep the bitboard/UCI foundation; carry forward Coach2's
accepted evaluation,search,time-management and correctness behavior. Then keep
improving speed,strength,clock use and reliability through evidence-driven cycles.
A port milestone,green suite,completed match or accepted candidate is a checkpoint,
NOT completion of the continuous improvement program.

Frozen source reference: efc9907e55ab2f4550b71d1cc767c6eb3c0932dd / v2.0.0.
Current baseline policy: [COACH2-SUCCESSOR-BASELINE.md](COACH2-SUCCESSOR-BASELINE.md).
Read remote source,latest evidence and ledger at each restart;do not assume
historical bootstrap identifiers are current reference builds.

## Ordered Checkpoints

1. Inventory accepted Coach2 behavior and defaults;create frozen reference
   runner,shared legal histories and reproducible component-level oracle data.
2. Port tuned evaluation and dependent state first. Compare every component,
   total and phase/rounding/sign convention against Coach2. Cover colour flips,
   promoted material,mobility,pawn/minor/endgame terms,trapped rooks,castling
   history and passed-pawn stopper caps. Record explicit adaptations.
3. Bring accepted search features across in dependency order:ordering/history,
   PVS,SEE,LMR,null move,razoring/pruning,singular extensions and root/mate
   verification. Preserve reliable fallback,interruption and draw/TT semantics.
   Derive actual behavior from code,not feature names alone.
4. Bring accepted clock policy across:soft/hard limits,stability,plateau gates,
   overhead and unfinished-iteration safety. Test true remaining-clock controls
   as well as fixed movetime;never hide forfeits with expanded margins.
5. Establish the intended full Rust candidate against released Coach2 on
   independent paired openings. Assess tactical/endgame reliability,match
   outcomes,clock losses and performance separately. A smoke is not proof.
6. Continue profiling,mining independent evidence,ranking hypotheses,testing
   narrow improvements and recording accepted/neutral/rejected outcomes.
   Reassess the next hypothesis when a cycle ends;do not stop for routine
   approval of the next reversible branch-scoped experiment.

Do not spend the next cycle on unrelated bootstrap-only tuning while accepted
Coach2 behavior is still missing. A measured,documented alternative is allowed
if it advances the successor objective better;explain the evidence and tradeoff.

## Compatibility And Correctness

Follow [PORT-AUDIT1-DECISIONS.md](PORT-AUDIT1-DECISIONS.md). Released-score
parity is a compatibility oracle,not proof that released behavior is correct.
Retain original Rust correctness gates;separate known reference defects and
any corrected evaluation treatment. Require independent input legality,
explicit OpeningVariety=false for Coach2 search comparisons,and bound-aware
root/mate oracles. Broaden adversarial coverage before claiming symmetry.

## Evidence And Acceptance

Keep default settings unchanged unless promotion is explicitly authorized.
Isolate ports/policy changes so comparisons identify one treatment at a time.
Full relevant release tests,strict formatting/Clippy,legal PVs,root filters,
mate distances,repetition/rule50,TT reuse and interrupted-search/lifecycle gates.
No silent waivers,snapshot refreshes or rebaselining.

Representation-preserving optimizations require exact depth/nodes/raw scores/
bestmoves/PVs against same-source and pinned controls. Intentional ports and
search/eval changes require component/score/optimal-root correctness oracles;
do not demand identical trees across languages or different algorithms.
Retain old Rust exact guards as regression evidence,not as the new strength goal.

Benchmarks:serial alternating order after builds,fixed corpora/settings,
control drift and short samples reported. Shared-host times remain descriptive.
Matches only with justified prior evidence,fixed prospective settings/distinct
paired starts and independent legal/protocol/clock validation. Never reroll
seeds,hosts,thresholds or treatment values until favorable;retain failures.
No pooled Elo or confidence claims from correlated/reused small samples.

## Continuous Operation And Boundaries

Work within platform/user allowances;no promise of endless background execution
or visibility into remaining credits. Continue while active and execution permits,
without routine prompts. Stop on explicit user pause/stop,platform limits,or a
genuine blocker requiring input. Do not label the whole program complete because
a candidate is found. Use bounded jobs and durable handoff evidence at checkpoints.

Codex work stays cloud-only via GitHub APIs and standard hosted Actions:
sirslice71/Coach-Chess-Engine,branch codex/coach-3.0,coach3/ and its workflow.
One bounded workflow at a time,short retention,report-only research artifacts.
No local operations,paid/larger runners,secrets/billing changes,force-push,
main/Coach2/Muse/bot/release/version changes or default promotion unless
separately authorized. The finished Coach2 release was a separate authorization,
not standing permission for further release edits.

Do not assume external collaborators have started work.
See [COLLABORATION-BRIEFS.md](COLLABORATION-BRIEFS.md) for proposed separate roles.

## Durable Handoff

Maintain [HANDOFF.md](HANDOFF.md) and IMPROVEMENT-LEDGER.md after each substantive
code/evidence change and before ending a working turn. Record source SHA,live
run/job IDs,actual outcomes,failures,pending work and exact next action. Keep
[CLAUDE-IMPLEMENTATION-GOAL.md](CLAUDE-IMPLEMENTATION-GOAL.md) aligned with the
full objective for a user-authorized takeover;do not narrow it to the current
checkpoint. Never depend on private chat memory. A takeover requires coordination,
not concurrent Codex/Claude writers. Revalidate remote head and saved job first.

## Low-Usage Handoff Rule

User-authorized operating rule (2026-12-16), part of this continuous goal:

- While actively executing, read current account limits with get_usage_limits when available about every15minutes, before a substantial new task/workflow, and at major checkpoint boundaries. This is not a background schedule and cannot check while the agent is not executing.
- Prefer the codex entry in rateLimitsByLimitId and its300-minute window. remainingPercent=clamp(100-usedPercent,0,100). Missing/null data means unavailable,not zero. Account usage can include other chats.
- If five-hour remainingPercent is BELOW5, begin handoff immediately. Start no new implementation,build,search,match,large analysis or workflow. Do not wait for an already-running hosted job to finish;save its exact source/run/job and observed status.
- Save only the smallest practical checkpoint:HANDOFF.md+ledger,source/pending state,full-goal link,next safe action and any uncommitted work. Aim to spend at most1 additional percentage point and never deliberately budget more than2. Metering is rounded/shared and future cost cannot be guaranteed;avoid long wrap-up work and prioritize an immediate brief handoff over an exhaustive report.
- Show a prominent chat message headed **CLAUDE HANDOFF NEEDED: LOW CODEX USAGE**, including last-read remaining percentage/reset time when available,branch,handoff link and pending job. Do not put private account identifiers/tokens or usage snapshots in public Git.
- This is explicit conditional user authorization to pause the active goal for low usage. After the minimal handoff and visible notification,call update_goal(status=paused),report the returned status and stop goal work. Do not pause early while above the threshold or autonomously resume later;the user can resume after reset or activate Claude takeover.
- Keep handoff current in advance so abrupt quota exhaustion loses no essential state. If the quota tool is unavailable,report that limitation without inventing usage or claiming the threshold fired.
