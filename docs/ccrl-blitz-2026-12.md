# Coach 1.0.1 CCRL Blitz Result

Coach 1.0.1 received its first independent CCRL rating in December 2026.

> **Update (mid-December 2026):** after 390 additional games (896 in total), CCRL now
> lists Coach 1.0.1 at **1597**. The table and breakdown below describe the
> original 506-game result (1604 +/- 26).

## Published Result

| Measure | Result |
| --- | ---: |
| CCRL Blitz rating | 1604 +/- 26 |
| Time control | 2 minutes + 1 second per move |
| Games | 506 |
| Wins | 217 |
| Losses | 202 |
| Draws | 87 (17.2%) |
| Score | 51.5% |

The result is listed on the
[CCRL Blitz rating list](https://computerchess.org.uk/404/index.html), and the
complete game collection is available through the
[CCRL games archive](https://computerchess.org.uk/404/games.html).

CCRL describes this list as game-in-2-minutes plus a 1-second increment on
benchmark-equivalent hardware, with pondering off and equal 128 MB or 256 MB
hash settings for single-CPU engines.

## PGN Breakdown

The supplied 506-game PGN covers November 21 through December 3, 2026. Coach
played exactly 253 games with each color.

| Coach color | Wins | Losses | Draws | Score |
| --- | ---: | ---: | ---: | ---: |
| White | 125 | 93 | 35 | 56.3% |
| Black | 92 | 109 | 52 | 46.6% |

Coach faced 16 engines and scored at least 50% against 10 of them. Its largest
positive scores were 65.5% against EnkoChess 190817, 61.3% against Zoidberg
0.1, and 59.4% against both Jester 0.84 and Tom Thumb 0.4. Its lowest scores
were 40.6% against Celestial 1.0, 42.2% against Adamant 1.7, and 42.2% against
Vicki 0.041a.

Games averaged 141.7 plies (70.9 moves), with a median of 134 plies. Drawn
games were longest, averaging 172.7 plies.

## Interpretation

- This 506-game independent result supersedes the provisional local-pool
  rating and is stronger evidence than earlier 20- or 50-game smoke matches.
- The earlier Lucas Chess R estimate of 1585 is numerically close, but it is a
  position-test estimate on a different scale and should not be treated as a
  second measurement of the CCRL rating.
- The 9.7-percentage-point White/Black score gap is the clearest broad
  diagnostic for future opening and game-analysis work.
- Coach scored 11 wins, 14 losses, and 7 draws against Shallow Blue 2.0.0
  (45.3%) despite holding the higher overall CCRL rating. This shows why local
  head-to-head results should not be used as a standalone rating estimate.
- ECO-level results are useful for selecting positions to inspect, but the
  samples are too small and are influenced by the shared CCRL opening book.
  They do not justify hard-coded opening preferences by themselves.
