# G2 PV-delay diagnostic: no candidate to promote

Base50aea558c74560b6fa96ae2e71fc62adb20cc5dc; branch codex/coach3.2-g2-pvdelay only.
Tested source4ec304f87d7b8f07f85fbaebc653866932e5df17.
Green CI [50362160475](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50362160475); reproduction [50361022525](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50361022525).

## Bottom Line
The single opt-in counterfactual is REJECTED as a solution: no mate-event improvement on the frozen100 and a new incomplete-PV result at end-e11 depth12. Do not merge, enable, package or replace Sir's parked G2 pack.

Muse20's hist-g11_9 result was a mate-SCORE delay, not a proven complete-PV delay, in KS-OFF 3.0 builds. This branch is based on frozen KS-ON RC. With Muse's UCI Hash64 fresh depth method, off, pawn, G2 and candidate all first report mate AND a legal complete mating PV at requested depth13. No first-event delay reproduces in that configuration. At depth16 pawn's PV becomes incomplete again, despite retaining mate score; G2/candidate remain complete. First-event metrics are not a guarantee about later depths.

Target FEN: 1nk2r2/5ppp/2p5/2b5/8/2B2q2/1pKP4/8 w - - 0 28.
Total non-pawn material2320cp exceeds G2's1500. Search-influential raw values exceed its1500cp raw cutoff; G2 suppresses useful correction and follows correction-OFF, rather than merely failing to fire.
The isolated trace retained identical nodes/scores/PV at lab depth11; histogram is in reproduction artifact. At lab Hash32, off and G2 are exactly equal through depth13. Pawn diverges at depth6: -2321/19417nodes vs G2 -2307/19775, same PV; first PV divergence depth7. Hash32 pawn first reports mate at13 with an incomplete PV; G2 stays finite at13. Do not conflate this with Hash64.
Precise causal pruning-site attribution and a reproduction of original KS-OFF11/12 result remain uncompleted; no claim of a proven engine bug or fix.

## Counterfactual
corrhist-mateguard-pvdelay, OFF by default, implies medium. Material cutoff unchanged1500; finite raw cutoff relaxed1500->89936 (mate threshold90000 minus maximum pawn correction64).
Only Cargo feature and feature-selected constant change runtime code. No learning, pruning, PV reconstruction, UCI, default or time policy change.
Existing boundary/learning tests exercise the selected thresholds. Failed candidate retained only for reproducibility, not acceptance.

## Gates
Full unfiltered suites: default215, medium219, candidate219; zero failures/ignored/filtered; rustfmt and all-target Clippy pass.
G2-OFF default KS-ON byte-identical to unmodified dca6839392a6521b7975cacc4c9b3629dd5a624d on complete37 search and RC57, with explicit bestmove/score/nodes/PV proof. All815 clock/280 virtual-clock/327 UCI command outputs identical too. See parity.json and CI artifact pvdelay-disabled-parity.

## Before/After
Frozen100 fixtures byte-unchanged SHA54dd3dad180fd4e955a60e3c913d12845b664285d9be04a6a077e1afe36730b8.
Original fresh lab32 method depth1..16, stop after both expected-sign mate and complete expected-winner legal PV. KS ON in all variants; no incomplete measurements.
Vs correction-off:
- Pawn: mate score9later/86equal/5earlier; complete PV9later/84equal/7earlier.
- G2: mate score100equal; complete PV98equal/2earlier.
- Candidate vs G2:100equal on BOTH events.
37 UCI positions Hash64, every requested depth1..12, full legal replay:
- 29positions show neither event within12; absence is not a proven miss through16.
- G2 vs off:8equal first mate,8equal first PV.
- Candidate vs G2:8equal mate events;7equal PV events and end-e11's complete PV missing through12 (G2 completes at12).
- hist-g11_9 extended separately through16: all first mate/PV13.
Timings candidate vs G2: frozen100 -0.03%;37 sweep +2.44%; targetd13 four alternating paired repeats median -4.29%. Descriptive hosted-runner/process-inclusive timings, variable work-to-event and scheduling noise; not a speed confidence interval or strength claim.
Hash64 targetd13: G2 6613906nodes, mate-7,7.881s; candidate6568323nodes, mate-7,7.718s in initial sweep. Repeated target timings separately saved.

Full raw results: [pvdelay-report](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50362160475/artifacts/17257391569), [target](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50362160475/artifacts/17256273161); retention30days. Committed summaries and complete target rows below preserve key evidence.

## Claude Handoff / Low-Usage Stop
Codex five-hour remaining allowance fell below5% after CI completed. Stopping now under Sir's standing rule; no new experiment queued.
No good fix demonstrated. Next safe step, only on this diagnostic branch if Sir continues: reproduce Muse's original KS-OFF pawn vs G2 at Hash64 depths10..13 using the frozen source, then trace the first correction-dependent pruning divergence. Keep raw1500 counterfactual rejected; do not tune thresholds blindly.
Protected parked G2 remains50aea55; release-prep8be187e; RCdca6839. No game, pack, tag, release, merge or protected-branch write performed.
