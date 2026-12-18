# Non-Pawn Correction History (Half Weight) Pack

Two engines from the same source (Codex, branch codex/coach3-corrhist-nonpawn, commit 655af3c, CI run 50202750259): `coach3-half-v3.exe` (pawn correction plus non-pawn correction at half weight) against `coach3-pawn-v3.exe` (pawn correction only). Both are PGO x86-64-v3 builds. Half weight replaces the full-weight candidate because full weight missed a forced mate at depth 6 in the hist-g11_20 sentinel and half weight does not.

## How to run

1. Unzip this folder anywhere.
2. Double-click **RUN_NPH_PACK_10s.cmd** (1,500 games at 10+0.1).
3. A 2-game clock check runs first. It should print a first `go wtime 10100`. Press Enter to start the match.
4. If it passes, run **RUN_NPH_PACK_60s.cmd** (60+0.6, expect `go wtime 60600`, about 6 times longer).

fastchess.exe and 8moves_v3.pgn are found automatically next to this folder or in Desktop, Downloads or Documents; otherwise the script asks. A stopped run resumes when the same launcher is run again. Results go to `matches\nphalf_vs_pawn_<tc>\SUMMARY.txt`.

## Match settings and verdict

fastchess, 750 opening pairs (each opening played with both colours), 8moves_v3 in random order, Hash 16, OpeningVariety off, 18 games at a time.

Above 50% passes; 48 to 50% gets one retest; under 48% is rejected.
