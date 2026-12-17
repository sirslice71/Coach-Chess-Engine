# King Safety Pack

One engine, two settings: `coach3-v3.exe` with **KingSafety on** (coach3-ks) against the same engine with it **off** (coach3). Both include correction history; time management stays off on both (its own pack decides it). Built from branch `claude/coach3-king-safety`; see `SOURCE-COMMIT.txt`.

## How to run

1. Unzip this folder anywhere.
2. Double-click **RUN_KS_PACK_10s.cmd** (1,500 games at 10+0.1).
3. A 2-game clock check runs first. It should print a first `go wtime 10100` and say KingSafety was set 4 times. Press Enter to start the match.
4. If it passes, run **RUN_KS_PACK_60s.cmd** (60+0.6, expect `go wtime 60600`, about 6 times longer).

fastchess.exe and 8moves_v3.pgn are found automatically next to this folder or in Desktop, Downloads or Documents; otherwise the script asks. A stopped run resumes when the same launcher is run again. Results go to `matches\ks_vs_corrhist_<tc>\SUMMARY.txt`.

## What KingSafety does

For each king it adds danger when enemy knights, bishops, rooks and queens reach the king's zone (its square, its neighbours and one rank further out): by how many attack and their weight, how many zone squares they hit, safe checking squares, and shelter files with no friendly pawn. It counts only with two or more attackers and an enemy queen, grows quadratically (capped at 400 centipawns), and fades out as pieces come off. The values are first guesses, not tuned. See `KING-SAFETY-PLAN.md` in the repository.

## Match settings and verdict

fastchess, 750 opening pairs (each opening played with both colours), 8moves_v3 in random order, Hash 16, OpeningVariety off, 18 games at a time.

Above 50% passes; 48 to 50% gets one retest; under 48% is rejected.
