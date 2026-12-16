# Legal King Capture Ordering Audit

Date: 2026-12-16. Status: prospective report-only investigation.

## Hypothesis, Not A Patch

Current frozen ordering uses10000+10*victimValue-attackerValue for tactics,
with king attackerValue20000. For legal king captures of pawn..queen this is
negative (-9000..-1000), below quiet priority0 absent a TT boost. King safety
has already been checked by legal move generation. A separate ordering-only
king attacker value could be worth testing, but no engine change yet.

Reconstruct only the frozen non-TT/non-history MVV-LVA rule from fully tested
source620216d0b14b83e98c08e9fe742ebf6badc3bb13; do not infer actual live TT
state/search rank. Root TT priority resets for the first iteration, but later
iterations/inner nodes may have a TT move. Historical own-eval drops and this
model do not prove optimality or a strength bug.

## Fixed Report Data And Selection

Input exactly packed smoke run49771469756/artifact16988001328/source3ccb.
Revalidate all3889 moves/positions/PVs/clocks,1072 exact saved comparisons and
profile counters as before. Preserve11-11-10 neutral score and reused16 starts.

For every legal saved root, enumerate legal king captures and quiet moves.
Record victim/static score,number of quiets before each king capture,
whether the played move captures with king,and counts by role/color/material.
Model promotions and EP as the original source does, not a new SEE rule.
NoTT rank model is explicitly not the actual search order; castling internal
king-to-rook representation only affects quiet ties, not strict capture-v-quiet
priority. No eval tuning, oracle-error claim or move quality selection.

Prospectively select up to6 examples: completed CP |value|<=1000,depth>=5,
gameply>=16,at least one legal king capture behind a quiet in the model.
Sort by gamePly then game number,one per opening COLOR PAIR,canonical dedup,
regardless of win/loss and not by favorable eval/drop. Preserve full history
commands and all unselected aggregate counts. Require at least2 distinct
opening pairs before considering an implementation. Synthetic queen/rook
capture-in/near-check fixtures verify only the model, not real match strength.

## Limits

Guard protected engine/Cargo/tests/runtime files unchanged since tested620216.
Only existing analyzers/their tests,workflow andCoach3 docs/evidence may differ.
One standard15min report-only job; pinnedchess1.11.2,report SHA checks,7day JSON.
No engine launches/builds/newsearches/games,local use,version/default/main/
release/billing changes,seed/host rerolls or threshold changes after results.
If examples are insufficient or hypothesis weak, record and pick another idea.
