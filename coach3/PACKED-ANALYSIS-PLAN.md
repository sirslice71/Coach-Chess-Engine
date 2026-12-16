# Packed Match Artifact Analysis

Date: 2026-12-16. Status: prospective report-only follow-up.

Input is exactly run49771469756,artifact16988001328,source3ccb351991b07ccd541ae065619f070da81caf77.
The32-game packed smoke was valid but neutral11-11-10. Median depth7 both
can hide depth-tail/phase differences; don't infer a strength gain from timing.

## Fixed Analysis

- Revalidate all PGN/protocol/PV/clock data with chess1.11.2, plus archived gate
  defaults/lineage/992+80 exact checks and plain/profile counter fingerprints.
- Depth histograms, median/p10/p90,max and depth>=6/7/8/9/10 counts by role.
  Report completed nodes/last-info time and manager durations separately.
- Stratify by material bins<=8,9..16,17..24,25..32 and gameply1..16,17..40,
  41..80,81+. Never drop slower/deeper-loss bins or claim sampled moves independent.
- Match exact normalized full position commands shared across roles, not just
  FENs that discard draw history. Only one observation per role/key; exclude and
  count duplicates explicitly. Report higher/equal/lower completed depths and
  ratios. Matching roots/history does not match warm TT or host scheduling.
- Reuse previously fixed clean-loss rules unchanged: candidate game losses,
  consecutive own-turn CP drop>=100,both |CP|<=1000,currentdepth>=5,gameply>=16,
  one largest per game,canonical dedup,cap10. Preserve full history commands.
  Mark overlap with existing10 mined gates; do not label moves oracle errors.
- Record paired/color outcomes and length/repetition draws. Retain neutral score.
  No seed/time-margin/clock/default/feature adjustment or game rerun.

One15-minute standard read-only Actions analysis job, exact downloaded report
artifact, seven-day JSON only. Guard against any protected engine/Cargo/tests/
runtime-source change since the completely verified3ccb source. Analyzer/tests,
workflow andCoach3 docs/evidence only; normal source changes still take full CI.
No local files/commands,engineprocesses,builds,newsearches or games.
Next implementation hypothesis must be chosen from evidence, not this result's score.
