# King Ordering Smoke Plan

Date: 2026-12-16. Preregistered after successful ordering correctness/perf trial.
Engine source frozen at c0201749e6bcf4f7d99a7f4d690a2e299ceeed82;
fully verified tool/source commit446cfecb039bf762b184cf2abf41701ced3a2576.
No rank-value tuning:1000 exactly. No default/version/main/local changes.

One standard hosted60min verification job,one smoke,no seed/host/margin rerolls.
Full1072 prior transparent gates plus200 exact/264 active policy,160 numeric
score/120 profile checks and strict suites before games. Prepare king binaries
before full pipeline; freeze/hash both sources and candidate,all builds finish
before comparisons/timings/games. Any error blocks acceptance.

Reference: q-tactical-ordering,eval-tables,q-legal-probe,q-batch-filter,
q-source-mask,packed-ordering,pvs,quiet-history,movetime-overhead.
Candidate: same plus king-capture-ordering ONLY. No profile,incompatible
secondary features,compact TT or additional policy changes.
Reuse verified history-control from full transparent bundle and history-candidate
from king bundle; never accidentally select compactTT history-candidate.

32 games/16 distinct smoke16 starts,paired colors,seed20261215,
200ms/move,Hash32,Threads1,concurrency1,ponderOFF,100 fullmoves cap,
fixed20ms manager margin,reserve unchanged. Existing pinned CuteChess1.5.1,
chess1.11.2 independent full legal-PV/PGN/protocol/clock validation.
Reports only,7-day artifacts; no engines/tool archives/staged source uploaded.

These are the SAME16 starts used for earlier probe/packed smokes,not held-out
strength evidence. King audit was mined from the packed smoke. Reuse supports
a controlled smoke,NOT independent confirmation,pooled Elo or confidence.
Do not interpret a favorable result as strength acceptance; retain W-L-D,color,
paired outcomes,draw/adjudication reasons,forfeits,depth/clock limitations.

No match if deterministic/provenance checks fail. Any clock/protocol/legality
error =>invalid smoke and investigation,never larger margins.
Record all outcomes; neutral/negative =>no identical rerun.
A promising result may justify a separately preregistered independent opening
policy and larger test later,not this plan silently expanding.
