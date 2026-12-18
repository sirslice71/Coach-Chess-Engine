# Non-Pawn Correction History Pack

One engine, two settings: `coach3-v3.exe` with **NonPawnCorrHist on** (coach3-np) against the same engine with it **off** (coach3). Both sides have pawn correction history; with the option off the engine plays exactly like the pawn-only match engine. King safety and time management are not in this build. Built from branch `claude/coach3-nonpawn` (Codex's non-pawn work merged onto the 3.0 head); see `SOURCE-COMMIT.txt`.

## How to run

1. Unzip this folder anywhere.
2. Double-click **RUN_NP_PACK_10s.cmd** (1,500 games at 10+0.1).
3. A 2-game clock check runs first. It should print a first `go wtime 10100` and say NonPawnCorrHist was set 4 times. Press Enter to start the match.
4. If it passes, **RUN_NP_PACK_60s.cmd** runs the same match at 60+0.6 (expect `go wtime 60600`).

fastchess.exe and 8moves_v3.pgn are found automatically next to this folder or in Desktop, Downloads or Documents; otherwise the script asks. A stopped run resumes when the same launcher is run again. Results go to `matches\np_vs_corrhist_<tc>\SUMMARY.txt`.

## What it does

Besides the pawn-structure table, two more tables learn how far the search score differs from the static evaluation, keyed by each side's knights, bishops, rooks, queen and king. Each table adds at most 64 centipawns; all three together at most 192. Values are untuned. Codex's fixed-depth check: 3 of 37 best moves change and about 6% fewer nodes. One position misses a forced mate against Coach at depth 6 only and finds it from depth 7.

## Match settings and verdict

fastchess, 750 opening pairs (each opening with both colours), 8moves_v3 in random order, Hash 16, OpeningVariety off, 18 games at a time.

Above 50% passes; 48 to 50% gets one retest; under 48% is rejected.
