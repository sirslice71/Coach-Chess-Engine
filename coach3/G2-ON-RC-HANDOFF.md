# G2 on the frozen 3.1 RC - experimental HOLD

Base: dca6839392a6521b7975cacc4c9b3629dd5a624d. Only codex/coach3.2-g2 may change. RC, main, codex/coach-3.0 and v3.0.0 remain untouched.

Only corrhist-mateguard-medium is imported from e426969: skip APPLYING pawn correction if abs(raw)>=1500 or combined non-pawn material<=1500 (N300/B310/R500/Q900; no kings/pawns). Learning is unchanged. Raw includes RC king safety. Feature is off by default; RC KS-on/pawn defaults remain unchanged. No other guard presets, non-pawn corrections, eval/search/clock tuning or version bump.

Required: full feature-on/off tests; exact disabled comparison to RC across existing packs plus 57 RC positions; both PGO v3 pack engines; 20-game smoke only. Real 1,500-game scripts are on HOLD until Sir's KS 60+0.6 passes. No tag/release/merge.
