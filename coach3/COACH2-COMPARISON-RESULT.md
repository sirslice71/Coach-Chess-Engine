# Coach2 Versus Coach3 Paired Comparison Result

Plan: [COACH2-COMPARISON-PLAN.md](COACH2-COMPARISON-PLAN.md). One run, settings
unchanged, recorded as it came out.

## Run

- Source 54fd41c (plan, openings, validator and harness all in this commit and
  its parent 46e3d01). Run 49935406218: verify job 153909479149 SUCCESS (all
  gates, including the 327-command UCI gate), comparison job 153926431998
  SUCCESS. Artifact 17066502117 (not downloadable from the Claude cloud
  session; figures below are read from the job log).
- Trigger note: the job fired on 54fd41c itself because that commit's message
  body mentioned the `[coach2-compare]` tag. The plan was already committed in
  that same commit, before any game, so the run follows the plan; it is the one
  run for this candidate source and will not be repeated.
- Candidate passed the UCI parity gate again on the exact binary it played
  (327 rows, 0 mismatches) before any game.

## Result

Independent validation (chess 1.11.2): PASS on all 48 games. No time losses,
crashes, illegal moves, null moves, rejected commands or wrong settings.

| | Coach3 (Rust port) |
| --- | --- |
| Wins / draws / losses | 39 / 6 / 3 |
| Score | 0.875 (rough 95% interval 0.803 to 0.947 from pair scores) |
| Rough Elo | +338 (interval +244 to +502); CuteChess reports +338 +/- 145 |
| Pair outcomes (of 24) | 15 won both, 6 scored 1.5, 3 split 1-1, none lost |

All decisive games ended in mate. Draws: three by insufficient material and
three by repetition. Coach2's three wins came in games 29, 34 and 45.

## Interpretation

- Both engines run the same released algorithm (parity gates prove the
  evaluation, search, clock and UCI behaviour match), so the gap is speed: the
  Rust port searches deeper in the same time at 8+0.08 on the hosted runner.
- This is a bounded 48-game smoke at one fast clock, not acceptance, not a
  precise Elo and not a default promotion. Longer clocks, more openings and
  local idle hardware would give a different and likely smaller margin.
- Promoting coach2-search to default still needs the user's approval.
