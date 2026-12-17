# Coach3 Continuous Implementation Goal

This is the portable implementation goal for a user-authorized takeover, not a dispatch or an instruction to run a second concurrent implementation agent. Claude's earlier CLAUDE-CONTINUOUS-GOAL.md remains an independent-auditor brief until the user activates this takeover.

Read [HANDOFF.md](HANDOFF.md) first. Re-read current branch state, live job status and ledger before editing. Update HANDOFF.md and IMPROVEMENT-LEDGER.md after every source/checkpoint change and before ending a working turn; preserve failures and explicit pending work. Never depend on private chat memory.

## Original Active Goal

Continuously develop native Rust Coach3 as a faithful, measurably improved successor to released JavaScript Coach2.0.0, then keep improving strength, speed, clock use and reliability. Start now. Parity, tests, matches and individual candidates are checkpoints, NOT completion. While active and platform usage permits, choose the next evidence-backed task and continue without routine prompts. Honor explicit pause/stop and platform limits; do not promise unlimited background execution or visibility into credits.

Reference: sirslice71/Coach-Chess-Engine, Coach2 source efc9907e55ab2f4550b71d1cc767c6eb3c0932dd/tag v2.0.0. Work on codex/coach-3.0, coach3/ and its branch workflow. Read current remote source and coach3/CONTINUOUS-GOAL.md, COACH2-SUCCESSOR-BASELINE.md, IMPROVEMENT-LEDGER.md at restart; maintain these records. Old bootstrap commits are not the strength target. Rust3 is not yet a complete Coach2 port; no direct strength comparison exists.

ORDER: 1. Inventory released Coach2 behavior/defaults/options/dependencies and tests; establish frozen reference runner and shared legal full-history corpus with reproducible raw evaluation components. 2. Port tuned evaluation and dependent state first. Require component parity: phase/sign/rounding, colour flips, promotions, mobility, pawns/minors/endgames, trapped rooks, castling history, stopper caps. Document adaptations. 3. Carry accepted search across in dependency order: ordering/history, PVS, SEE, LMR, null move, razoring/pruning, singular extensions, root/mate verification, safe unfinished-iteration fallback. Derive semantics from code, not labels. 4. Port clocks: soft/hard limits, stability, plateau gates, overhead/interruption safety; test genuine clock controls and fixed movetime. 5. Compare intended full Rust candidate against released Coach2 on independent paired openings. 6. Continue profile/mine/rank/patch/test/measure cycles. Avoid unrelated bootstrap-only tuning while Coach2 behavior is missing. Evidence-backed alternatives must advance the same successor objective.

GATES: Full relevant release tests, strict rustfmt/Clippy, legal roots/PVs, mate distances, root filters, repetition/rule50/TT draw rights, interruption/recovery/lifecycle. Never silently waive failures, refresh snapshots or rebaseline. Transparent optimizations need exact depth/nodes/raw scores/bestmoves/PVs versus same-source and pinned controls. Intentional ports/policy changes need independent component/score/optimal-root oracles, not identical trees across different algorithms/languages. Retain old Rust guards as regression evidence, not strength acceptance. Changes stay isolated/opt-in; default promotion needs approval.

Measure serial alternating uninstrumented repeats after builds with fixed settings, short samples and control drift reported. Hosted timings, depth and NPS are not Elo. Matches only with justified prior evidence: bounded, fixed prospective settings/distinct paired starts, independent legal/protocol/clock validation. Never enlarge margins to hide forfeits or reroll seeds/hosts/thresholds/treatments until favorable. Retain negative outcomes/reused-evidence limits. King-ordering12-15-5/45.3125% and packed11-11-10/50% smokes are not strength acceptance.

CLOUD-ONLY: GitHub APIs and standard hosted Actions; no local commands/files/builds/searches/matches/Git/synchronization/bots. One bounded workflow at a time, short retention, report-only research artifacts. No paid/larger runners, secrets/billing changes, force pushes/concurrent overwrites, main/Coach2/Muse/releases/versions/local engine changes without separate authorization.

Collaboration: coach3/COLLABORATION-BRIEFS.md. Muse: frozen Coach2 semantics/reference export. Claude: independent audit/adversarial fixtures. Codex: Rust integration/cloud gates. Do not assume dispatch or concurrently edit collaborators' files.

## Runtime Capability Note

The original goal's warning against promising visibility into credits remains appropriate across tools/agents. This Codex app now exposes a read-only get_usage_limits tool; use it when available for current account usage, not goal token accounting. Claude must check its own available tooling and must not assume access to Codex account limits. No account usage details, tokens or secrets belong in public source control.

## User Decisions 2026-12-17 (answers to Muse's report 10 questions)

These are the user's own calls; follow them until the user changes them.
1. Refused positions: drop the unprompted `bestmove 0000` printed on a refused `position` command. Stay silent until the next `go`, which answers `info string No valid position...` and `bestmove 0000`. Low priority. This is an intentional Coach3 policy change, not 2.0.0 parity; record the UCI fixture difference explicitly. Done by Claude after the OpeningVariety merge (ledger: "Refused Positions Are Silent").
2. Unported 2.0.0 features: port `OpeningVariety` (with its released Caro-D5 and weights options) to the opt-in UCI front end with exact parity. Drop the environment rollback switches on purpose (COACH_TELEMETRY and the other env overrides); document them as deliberately not ported. Owner (user, 2026-12-17): Codex builds this port on branch codex/coach3-opening-variety (from 6664bf1); Claude leaves OpeningVariety alone and merges that branch once it is done and checked.
3. Draw bugs: keep both released 2.0.0 draw behaviours (mate on the 100th half-move scored as a draw; no insufficient-material rule in search) until the port fully matches 2.0.0. Then fix both together as one measured change, with its own oracle tests and Muse fixture update.
4. Matches: no new matches until full parity. Then run the prepared 1,500-game all3 PC pack (colour-symmetric eval against 2.0.0). Codex's long match at 60+0.6 (100 games on 38ed55f: 81W/14D/5L, validation PASS) is the last match before parity.
5. Muse checks only the heads Claude names as milestones, not every push.
6. Versioning (user, later on 2026-12-17): NNUE is Coach 4.0. Coach 3.0 is the hand-written engine (the 2.0.0 port plus measured gains: correction history, and TimeManagerV2 only if its pack passes), finished, then tagged and frozen as a release. Coach 4.0 is NNUE on its own branch started from 3.0 and tested against it. Ask the user for the exact tag name and contents before creating any 3.0 tag or release. Plan: [NNUE-ROADMAP.md](NNUE-ROADMAP.md).

## Takeover Prompt

Work on sirslice71/Coach-Chess-Engine, branch codex/coach-3.0. I authorize you to take over Coach3 implementation from Codex; do not run concurrent writers. Read coach3/HANDOFF.md, coach3/CLAUDE-IMPLEMENTATION-GOAL.md, coach3/CONTINUOUS-GOAL.md, coach3/COACH2-SUCCESSOR-BASELINE.md and the latest coach3/IMPROVEMENT-LEDGER.md. Verify the current remote head and the pending workflow before making changes. Continue the full parity-first Rust successor goal with its gates and boundaries; checkpoints are not completion. Keep the handoff current and do not ask me for routine next-step approval.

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
