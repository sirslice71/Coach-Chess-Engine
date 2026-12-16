# Packed Artifact Analysis Result

Date: 2026-12-16. Status: report-only passed, no engine launches.

Analysis `ad6ef8d2a582dcd79f96228b0261b629139aaed3`;
[run 49778825528](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49778825528)
passed15 validator+12 original-miner+16 new analyzer tests. Guard proved engine
unchanged from fully tested3ccb. Recovered/revalidated all1072 exact fingerprint/
legalPV/full-history comparisons across48 corpora, and all3889 played moves.

Plain/profile results and every non-timing counter agree: base2398308 nodes,
history1211186 each per standard depth5 corpus. No hidden tree change.

## Match Depth Evidence

Median completed depth7 both concealed distribution changes:

| Observation | Reference | Packed Candidate |
| --- | ---: | ---: |
| Moves | 1945 | 1944 |
| Depth>=6 | 1713 | 1816 |
| Depth>=7 | 1189 | 1292 |
| Depth>=8 | 713 (36.66%) | 871 (44.80%) |
| Depth>=9 | 332 | 353 |
| Depth>=10 | 73 | 84 |
| Median last-completed nodes | 263966 | 341119 |

306 exact normalized root+full-history commands occurred once per role.
Candidate was one ply deeper65 times,same241,never shallower. No duplicate
shared keys were excluded. Matching does not control warm TT or scheduling;
all last-info numbers exclude interrupted work. Unmatched positions/groups
are retained. These correlated moves are not independent strength samples.

By gameplies41..80, medians reference7/candidate8; by material<=8 both8,
with depth>=8 counts381/548 vs446/550. All material/ply bins, including
weaker tails and empty bins, remain in the full JSON. This supports the
throughput hypothesis but does not change neutral11-11-10/50% match score.

## Investigation Queue

Fixed prior loss rules found32 eligible CP drops and10 canonical new targets
from separate loss games. None overlap prior10 canonical mined gates. Do not
treat paired games9/10 from one opening as independent examples of an error.
Most positions are already unfavorable; own-eval drops alone do not prove
a wrong move, search bug or near tie. Full history commands are preserved for
later independent probes/oracles, not tuned now.

Next isolate fixed16-entry scratch for short packed-sort lists, with full-size
fallback and identical ordering/search counters. No new match, node pruning,
eval/clock/default/version change. [Prospective plan](SMALL-SCRATCH-PLAN.md).
[Full report and provenance](evidence/packed-analysis-20261216.json).
