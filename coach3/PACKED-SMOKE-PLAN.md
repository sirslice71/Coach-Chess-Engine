# Packed Ordering Smoke Plan

Date: 2026-12-16. Status: prospective; no games in this experiment yet.

The exact packed-ordering trial passed1072 comparisons and790 test executions,
with broad17-21% hosted throughput ratios. A bounded match can check that this
survives finite move budgets and that move/clock/process handling remains sound.
It cannot establish Elo, statistical acceptance or justify default promotion.

## Engines And Fixed Policy

Both normalized same-source uninstrumented builds from the full strict/exact/
counter pipeline. Reference: q-tactical-ordering,eval-tables,q-legal-probe,
q-batch-filter,q-source-mask,pvs,quiet-history,movetime-overhead.
Candidate: exactly the same plus packed-ordering.
Aspiration/cache/check-eval/heaps OFF. Hash32MB,Threads1,ponderOFF,concurrency1.

32 games,16 smoke16 starts, each paired with colors swapped. Seed20261215,
fixed200ms/move,max100 fullmoves/game then reported length draw.
Use exactly the16 previously declared starts in CLOUD-SMOKE-PLAN.md, not a
new/held-out opening sample: earlier q-probe smoke used these same starts.
No selection by favorable score, no Elo inference or pooling across runs.

Manager tolerance20ms, never increased after a failure. Existing25ms engine
MoveOverhead/reserve enabled symmetrically, not changed for this match.
Capture protocol manager/receipt timestamps and independently replay all PGN
moves/positions/PVs with pinned chess1.11.2. Require configured options and
no illegal moves/forfeits/crashes/warnings; retain any failure/low score.
Receipt timestamps are not general realtime guarantees.

## Tools, Gates And Limits

Reuse pinned/hash-checked official CuteChess1.5.1 external GPL test tool and
its asset/hash/license provenance from CLOUD-SMOKE-PLAN.md; no code imported
into MIT Coach, no tool/executable archives published. Engine version/defaults
remain unchanged. Source files and every selected binary must still match
the just-completed gate manifest, including80 mined exact checks.

One standard hosted job<=60min includes full strict/exact pipeline plus finite
match. No concurrent/paid/larger runner, local work, main/release changes,
seed/margin reroll or repeat until score favorable. New gate timings are
context only: keep the original selection evidence, do not replace it with
a luckier host result. Seven-day report-only artifacts, no executables/staging.

Report candidate W/L/D explicitly, paired/color outcomes, score/depth/clock
observations and limitations. Keep opt-in even if favorable. If the match
fails, investigate existing artifacts before another game.
