# Coach Elo Calibration

This document records Coach's official CCRL result, earlier local engine-pool
rating estimates, and the tournament conditions used to produce them.

## 2026-12-07 Coach 1.0.1 CCRL Blitz

Coach 1.0.1 is rated **1604 +/- 26** on the CCRL Blitz list at 2 minutes plus
1 second per move. The initial independent sample contains 506 games: 217
wins, 202 losses, and 87 draws for a 51.5% score. As of mid-December 2026, after 390 additional games (896 in total), CCRL lists Coach 1.0.1
at **1597**.

This is Coach's primary published engine rating. It supersedes the provisional
local-pool rating below for public strength claims. CCRL ratings are not human
FIDE or USCF ratings and should not be presented as such.

See [`../../docs/ccrl-blitz-2026-12.md`](../../docs/ccrl-blitz-2026-12.md) for
the full breakdown.

## Historical Local Calibration

The following rating is a local engine-pool estimate. It is not directly
equivalent to FIDE, USCF, CCRL, or CEGT ratings.

## 2026-07-17 Coach RF Production Clean Gauntlet

### Assigned reference ratings

| Engine | Assigned Elo |
|---|---:|
| Stash 9.0 | 1330 |
| Shallow Blue 1.1 | 1455 |
| Shallow Blue 2.0 | 1617 |
| Eques 1.0 | 1750 |

### Overall result

```text
Wins:      172
Losses:    184
Draws:     44
Completed: 400 / 400
Score:     48.5%
```

### Results by opponent

| Opponent | Games | Wins | Losses | Draws | Score | Coach performance Elo |
|---|---:|---:|---:|---:|---:|---:|
| Stash 9.0 | 100 | 70 | 19 | 11 | 75.5% | 1526 |
| Shallow Blue 1.1 | 100 | 53 | 35 | 12 | 59.0% | 1518 |
| Shallow Blue 2.0 | 100 | 33 | 58 | 9 | 37.5% | 1528 |
| Eques 1.0 | 100 | 16 | 72 | 12 | 22.0% | 1530 |

### Rating conclusion

Combined logistic estimate:

```text
Coach RF Production: 1525 Elo
Approximate 95% range: 1488 to 1563
```

Working rating for future testing:

> **Coach RF Production 1525 Elo**

The four individual performance estimates ranged from 1518 to 1530, providing
strong internal consistency across the opponent ladder.

### Tournament conditions

- 100 games against each opponent
- 400 total Coach games
- CuteChess gauntlet
- Time control: 20 seconds plus 0.2 seconds per move
- Concurrency: 4
- Rodent Polyglot opening book
- Book depth: 8
- Paired openings with colors reversed
- Restart and recovery enabled

### Notes

- This was the replacement gauntlet after Casper rev4 was removed.
- Casper was excluded because it produced all 29 illegal moves in the earlier
  contaminated tournament.
- Coach itself did not reproduce a promotion-output defect.
- This 1525 local-pool estimate is historical and was superseded by the
  independent CCRL Blitz result above.
