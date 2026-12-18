# Clock-Lead Extension: Opt-In Candidate And PC Packs

Base: released v3.1.0, 8be187e301062810d0acd5d743971f54d37ff70b.
Branch: codex/coach3.2-clock-lead. Verified runtime:42948221cec9cf81a567ec8abb2031f84f9cf4ac.
Packed source:fc6e3591da03187063028701da5090a96d522ae9; runtime files compared byte-for-byte to the verified source before building.
Candidate only. No release/tag/version bump, default promotion, G2/PV-delay edits or real1,500-game run.

## Current 3.1.0 Clock Policy

- UCI parses wtime/btime/winc/binc. Allocation selects only the side-to-move's clock and increment; opponent time does not influence allocation, stability or plateau decisions. Both clocks must be present to select clock mode.
- Moves-to-go: opening30, otherwise at least24 (phase values below24 are floored). Explicit positive movestogo is capped100.
- Complexity multiplier includes check, mobility, captures and late-opening reinvestment; maximum1.6. Non-urgent opening throttle: x0.30 through move 6, x0.55 through 8.
- Reserve:100ms safety when remaining>1s, otherwise 50ms, plus Move Overhead(default 50ms), plus20% of remaining at<=5s or8% at<=15s.
- Allocation is floor(usable/movesToGo*complexity +0.75*ownIncrement), clamped to existing minimum floors and the percentage cap. MiddlegameBoost defaults0.
- For go movetime M, hard=max(M-MoveOverhead-5,0), with no soft/plateau limit; go depth has no clock deadline.
- Clock hard span=max(alloc-5,0). Initial soft=0.55*hard by default. The 55% is a configured fraction of HARD, not an average fraction of SOFT actually used.
- Iteration stability rescales initial soft:0.6 for repeatedly stable bestmoves,0.85 for less stability,1.3 for changed moves; a finite score drop>=30cp adds x1.25. All are capped by hard. TimeManagerV2 defaultsfalse and is unchanged.
- Soft checked between iterations, not an interrupt inside one. A new iteration can finish beyond soft but must obey hard.
- Existing hard polling is coarse unless V2 is enabled: checks when main-node count is a multiple of1024. This can overshoot under scheduling or long quiescence; Move Overhead/reserves are not a formal OS guarantee.
- Plateau stop starts around depth7 with enough near-tied non-mate root rows and repeated bestmove. Its scaled gate threshold is min(90s,max(30s,40% of starting clock)); when active it requires stable score and at least max(increment,40%budget). An inactive gate is not a universal minimum-think floor.
- One legal move or mate-in-one in clock mode uses depth1. Normal mate stop and fixed depth/movetime behavior are unchanged.
- OpeningVariety can choose a table move with no search; matches here disable it for both engines.

## New Default- OFF UCI Option

ClockLeadExtension type check default false; strict true/false values, matching existing rejection style.
Only regular clock go plans can enable it; fixed depth, movetime, one-move/mate-in-one shortcuts and unsupported commands retain their old behavior.

Snapshot eligibility at go:
1. Fullmove>=13 (no extra opening spending).
2. Own clock>=5000ms; opponent clock>0; clocks/increments finite and increments nonnegative.
3. Own-opponent lead>=max(1000ms,20% of own clock).
4. During search, completed depth>=3 AND either bestmove changed in current/previous iteration or finite evaluation fell>=20cp. Mate-class current scores are excluded.

Action: extend the current stability-derived soft span by 25%, capped at 95% of the unchanged hard span, never reducing the old soft deadline. Recompute from the original span; no compounding. Only defer a plateau stop while that gated unstable extension is active and its soft deadline has not arrived.
Eligible searches poll the SAME hard deadline at every existing search check, including root-PVS boundary, rather than weakening any hard limit.
Low-clock allocation/reserves/Move Overhead/hard budgets never increase. Conditions are evaluated from the UCI clock snapshot for this move; eligibility is reconsidered on the next go.
Telemetry=true plus optionon adds an info string with extension-adjustment count and final soft span. Adjustment count is not proof that a move actually consumed more time.
This reduces policy risk but cannot guarantee against arbitrary OS stalls/GUI/network delays. Do not reduce Move Overhead.

## Verification

[Verification50394765198](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50394765198), source42948221:
- 219 full unfiltered cargo tests, zero failures/ignored/filtered; all-target Clippy -D warnings passes.
- Canonical formatting confirmed identical to committed source; Windows pack also runs strict rustfmt --check.
- OFF raw37 search output byte-identical to unmodified8be187e.
- OFF RC57 bestmove/score/nodes/PV and other search output byte-identical; ONLY the separately asserted additive ClockLeadExtension option declaration is excluded from handshake comparison.
- Existing815clock/280virtual-clock/327UCI-command packs pass with the same declaration-only exception for protocol handshakes, no score/node/time normalization.
- Unit gates cover both colours, fullmove 12/13, lead boundaries, increments0/100/600/2000ms, unequal increments, missing/bad clocks, low time, instability20cp, strict option parsing, fixed-depth parity and virtual hard-deadline safety.
- 43 synthetic clock cases,86 on/off runs:30 positions activated133 iteration extensions;0 hard-budget changes,0 noneligible output differences,0 eligible virtual hard overshoot.
- PGO candidate matches ordinary build on37/815/280 and the OFF published3.1.0 Windows EXE on all57 depth10 search replies, excluding only the new option declaration.

Example virtual case: own60000/opponent30000, increment600, fullmove20, ordinary starting board. Hard2839ms and initialsoft1561.45ms unchanged. Instability caused7 bounded soft adjustments; the search stopped by plateau at2393.99virtual ms, inside hard. Synthetic position/clock demonstration only, not a game or strength claim.

## Two 20-Game Smoke Matches

Same actual packed PGO candidate vs official3.1.0 EXE; Hash16, KStrue, TimeManagerV2false, OpeningVarietyfalse, Telemetrytrue,4concurrent, seed20261218,10 distinct colour-reversed8moves_v3 starts per clock.
Every PGN move replayed legally; pair colours and pentanomial accounting validated. No rerolls.

| Clock | Candidate wins-draws-losses | Score | Time losses / crashes / illegal moves | Lowest observed pre-move clock, either side |
|---|---:|---:|---:|---:|
|10+0.1 |10-1-9 |52.5% |0 /0 /0 |3.115s |
|60+0.6 |6-8-6 |50.0% |0 /0 /0 |16.476s |

Lowest clock is the minimum wtime/btime sent in logged go commands, not an inferred post-move/final-game clock; PGNs do not carry clock tags.
Smoke wall times109.1s and758.8s.
Extensions occurred on25 candidate moves at10+0.1(80iteration adjustments),11 at60+0.6(36adjustments). Thus real-game activation is demonstrated but sparse, not a blanket clock-spending policy.
These are startup/clock-safety smokes only, not strength acceptance or an Elo result.

## What The 55% Claim Actually Shows

Baseline engine only, arithmetic mean elapsed/INITIALsoft over clock-mode searches with a reported positive soft budget:
-10+0.1:74.89%,1119 observations.
-60+0.6:88.95%,1271 observations.
Candidate/baseline combined means75.85% and89.19%; every timing row is classified by engine name,0unclassified.
Therefore this evidence does NOT confirm55% average use of soft.55% is the INITIALsoft/hard configuration. Telemetry does not expose the baseline's later stability-adjusted soft deadline, so don't relabel these ratios as usage of that final dynamic limit.
Raw timing rows and stop/fullmove classifications are in the artifact clock-metrics.json files. These small samples are not a universal Lichess clock-use average.

## PC Pack

[Download coach32-clocklead-pack](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50396229484/artifacts/17271497862), green [Windows build/smoke50396229484](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50396229484).
Extract inner coach32-clocklead-pack.zip to a fresh folder.
- RUN_CLOCKLEAD_PACK_10s.cmd:1500 games at10+0.1.
- RUN_CLOCKLEAD_PACK_60s.cmd:1500 games at60+0.6.
Both750 colour-reversed opening pairs, concurrency18 like KS, Hash16,8moves_v3, pentanomial output, existing fastchess/book lookup,2-game clock precheck, manual Enter confirmation and resume support.
A:ClockLeadExtension=true; B:official3.1.0 (no unsupported new option sent to B).
No G2, PV-cache or non-pawn correction code. Candidate still identifies3.1.0; filename/label/source/SHA distinguish experiment, not a version promotion.
Both PGO x86-64-v3, no PEXT, same release recipe; candidate trained optionOFF.
Expected roughly30-90minutes /3-9hours depending on CPU/game length. No real1500 run launched here.
At the1500-game cap:>50%pass,48-50%near miss with one retest,<48%reject; smoke scores do not invoke that rule.
Fastchess/book not redistributed; pinned URLs/hashes in tools/coach32_clocklead/pins.json.

Inner ZIP SHA-256:3a71f32d531bd21645d21a9fda3451ceb1317405127cbfdb99c3004ac1ff6063.
Candidate EXE SHA-256:70812a63362bde98dc4435a75577c3cacd7fb688afab44b90ba13f27df0f6206.
Official3.1.0 EXE SHA-256:9eb1da2811f8ffdd76062dda9cc55898f1ffb4628049fe404623525b17090f5b.
Book SHA-256:5835239f88cc2c7511b177c32392a69f3ede21819cf0616f80a7f907cd21d17e.

## Scope / Hold

Only clock planning helper, time-stop integration and UCI option handling changed engine code. No evaluation, move ordering, pruning or version/default changes.
v3.0.0, v3.1.0, codex/coach3.2-g2@50aea55 and its PV-delay branch@896657b remain untouched.
Candidate pack ready for Sir's PC; NOT accepted or merged. Stop here pending match evidence.
