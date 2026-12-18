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

## Follow-up: Half Weight Is the Suggested Match Candidate

The default-off --corrhist-nonpawn-half build switch (Cargo feature corrhist-nonpawn-half) keeps pawn correction at full weight and halves each non-pawn fixed-point contribution before truncation, for a combined +/-128 cp limit. It has separate target/pgo-corrhist-nonpawn-half-* outputs. Full weight retains its +/-192 cap. Both non-pawn builds now skip correction near the static mate band and never create or erase a mate-class raw score; pawn-only/off paths are unchanged.

The full-weight hist-g11_20 delay is a quiescence horizon effect, not arithmetic crossing the mate band. Half weight restores that row's depth-6 mate score. See results/corrhist-nonpawn-followup-20261217/REPORT.md and the complete 37-row and ten-mate data there, including the complete-PV limitations.

The newer weighted Windows PGO v3 artifact has coach3-pawn-v3.exe, coach3-full-v3.exe and coach3-half-v3.exe:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50202750259/artifacts/17185783834

For the proposed 1,500-game match use pawn as control and half as candidate, with identical Hash, clocks and paired openings. This remains an experiment; no playing-strength result is available and no match was launched.
