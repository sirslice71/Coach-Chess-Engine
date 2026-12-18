# Clock Use Pack

One engine, two settings: `coach3-v3.exe` with **ClockUse on** (coach3-cu) against the same engine with it **off** (coach3). Both include correction history; KingSafety, non-pawn correction history and TimeManagerV2 are not in this build or stay off (each has its own pack). Built from branch `claude/coach3-clock-use`; see `SOURCE-COMMIT.txt`.

## How to run

1. Unzip this folder anywhere.
2. Double-click **RUN_CU_PACK_1+1.cmd** (1,500 games at 1+1, the Lichess bullet time control).
3. A 2-game clock check runs first. It should print a first `go wtime 61000` and say ClockUse was set 4 times. Press Enter to start the match.
4. Optional, if 1+1 passes: **RUN_CU_PACK_3+2.cmd** (180+2, expect `go wtime 182000`, about 3 times longer).

A 1+1 game takes a few minutes, so 1,500 games at 18 at once take several hours. fastchess.exe and 8moves_v3.pgn are found automatically next to this folder or in Desktop, Downloads or Documents; otherwise the script asks. A stopped run resumes when the same launcher is run again. Results go to `matches\cu_vs_corrhist_<tc>\SUMMARY.txt`.

## What ClockUse does

Released Coach 2 stops each search after about half of its planned time, and its plan shrinks with the clock, so in increment games it keeps 40 to 50% of its starting clock to the end. With ClockUse on, in games with an increment and while the clock holds more than 15 increments, each move's planned time is 1.5 times the released plan, but never more than 20% of the remaining clock. Below that reserve, without an increment, or with moves-to-go, it plays exactly as released. The stop rules (plateau gate, soft and hard limits) are unchanged.

## Match settings and verdict

fastchess, 750 opening pairs (each opening played with both colours), 8moves_v3 in random order, Hash 16, OpeningVariety off, 18 games at a time.

Above 50% passes; 48 to 50% gets one retest; under 48% is rejected. Losses on time are a failure whatever the score.
