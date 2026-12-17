# Non-Pawn Correction History Pack

This is an opt-in experiment, not a new default or a strength acceptance.

Control: coach3-pawn-only-v3.exe (feature coach3-corrhist).
Candidate: coach3-pawn-nonpawn-v3.exe (feature corrhist-nonpawn, which includes pawn correction).
Both are PGO x86-64-v3 builds from the same feature-branch source commit. These CPU-specific binaries require the x86-64-v3 instruction set.

Build them from coach3/:
```powershell
python scripts/build_pgo.py --cpu x86-64-v3 --corrhist
python scripts/build_pgo.py --cpu x86-64-v3 --corrhist-nonpawn
```
The candidate also accepts --corrhist --corrhist-nonpawn. Its target/pgo-corrhist-nonpawn-* stages never overwrite target/pgo-corrhist-*.

For the intended 1,500-game comparison, use pawn-only as control, not coach3-baseline-v3.exe (which has no correction history). Keep clocks, Hash, one search worker, opening policy and adjudication equal; pair each start with reversed colours. Disable OpeningVariety for externally paired starts. No match is launched by building or downloading this pack.

Two additional tables are keyed by each colour's non-pawn piece types and squares (including kings, excluding pawns), then by side to move. Each uses the existing pawn learner's grain=256, depth weight clamp 1..16, denominator=256 and per-table limit +/-64 cp. Contributions are added after each is truncated to centipawns: pawn + white non-pawn + black non-pawn, maximum +/-192 cp. This intentionally increases the possible total correction and may overcorrect; playing strength is unproven. No optional minor/material table is included.

See the JSON build records, SOURCE-COMMIT.txt and the separate 37-position diagnostic artifact for provenance and observed behavior.
