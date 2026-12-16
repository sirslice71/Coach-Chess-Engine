# Packed Ordering Smoke Result

Date: 2026-12-16. Status: valid smoke, neutral strength result.

Source `3ccb351991b07ccd541ae065619f070da81caf77`, unchanged engine since `500c60871c3f1d763d17d3f5b2e07ca9cfc1eebc`.
[Hosted run 49771469756](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49771469756)
passed790 test executions,1072 exact checks and all strict/profile/compatibility/
source boundaries before the one finite match. Independent validation replayed
all3889 played moves and reported PVs, with no protocol/clock/process failures.

Candidate **11 wins,11 losses,10 draws;50.0%**. Four paired starts better for
candidate,four worse,eight tied. CandidateWhite7-6-3,Black4-5-7 (W-L-D);
White overall53.125%. Five repetition andfive100-fullmove-cap draws.
Median completed depth7 both, maxmanager177ms each,maxlastinfo175ms each.
No missing completed depths. Last-info nodes/time exclude interrupted work.

Both roles used identical preferred history/source-mask stack, only candidate
added packed-ordering. Fixed200ms,Hash32MB,Threads1,concurrency1,ponderoff,
16 paired starts,seed20261215,20msmanager tolerance never raised.
Starts are the same prior smoke16 set, not a new held-out sample.

Keep broad fixed-depth throughput evidence as a promising opt-in speed result,
but this small neutral match does not establish strength improvement or safety
at all clocks. No Elo inference, favorable-score rerun, margin/seed tuning,
default/version/main/release/local change. Do not substitute the later gate
host timings for the original selection evidence.

Next report-only pass: inspect depth/phase/completed-node distributions and
shared exact root-position+full-history observations, while preserving TT/
scheduling differences as a limitation. Mine fixed clean losses as investigative
positions, not proven errors or near ties. No builds/searches/games.
[Analysis preregistration](PACKED-ANALYSIS-PLAN.md).
[Full derived result](evidence/packed-smoke-20261216.json).
