# Coach4 KS Merge In Progress
Base coach4/nnue frozen at cc79359679b76aed7c1307e8aa41e8b9a93ca65c.
New branch only codex/coach4-ks-merge. Do not push to coach4/nnue.
KS module copied exactly from 8be187e; option defaulttrue when feature built.
Cargo defaults remain[] to preserve existing feature modes. PGO --nnue adds KS feature;
ordinary fallback build needs coach3-corrhist,coach4-nnue,coach3-king-safety.
NNUE evaluation early return remains before KS, unchanged. No NNUE math changed.
CI runs requested three full test modes, plus 37+RC57 comparisons to release31 and NNUEbase.
Net comparison currently uses repo hand-made fixture, NOT trained net. Need real-net repeat
when trained net is available; do not claim that has been done.
Unverified source checkpoint: inspect CI failures, format code and add persistence/toggle
tests; existing snapshots may need feature gating matching released31 values.
No tag/release, no games. G2 branches now parked (PARKED.md only).
SPRT template already completed on clock-lead ff0db817 / f948731, CI50402249526 green.
Sir cancelled G2 60s retest; do not run prepared SPRT G2 pack.
