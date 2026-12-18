# Pawn Correction Mate Guard: Preregistered Experiment

Base: c9578b6a66c74c3d269db01d9be2b978589b0379 (released v3.0.0). Frozen 100-position corpus: f4efce2093463f1f8510a0a12f9f1ed7e0434255, unchanged bytes SHA-256 54dd3dad180fd4e955a60e3c913d12845b664285d9be04a6a077e1afe36730b8.

Before any experiment is run, three inclusive OR gates are fixed:
- G1: |raw| >= 2000 cp OR total non-pawn material <= 1000 cp. Conservative protection for overwhelming static scores and bare-queen/two-rook-or-less endings.
- G2: |raw| >= 1500 cp OR non-pawn material <= 1500 cp. Adds queen-vs-rook endings while keeping typical middlegames outside the material gate.
- G3: |raw| >= 1000 cp OR non-pawn material <= 2000 cp. Broad diagnostic rollback including the delayed QN-vs-R, RR-vs-Q and RBN-vs-R families. This is intentionally at risk of losing useful learned corrections.

Non-pawn material means both colours' N/B/R/Q only, using Coach's existing SEE units N=300, B=310, R=500, Q=900; kings and pawns excluded. All thresholds are fixed before outcomes. The guard skips application only; update eligibility, learner arithmetic, evaluation and search policy stay unchanged. No runtime UCI option/line or default changes.

Build feature corrhist-mateguard selects G1 and implies pawn correction. Optional features corrhist-mateguard-medium and corrhist-mateguard-wide select G2/G3; all are off by default. If selectors are combined, wide wins over medium (deterministic, no all-features compilation error).

Run all five variants on the same 100 FENs and requested-depth policy (1..16). Both raw White-relative and normalized side-relative scores are retained. Complete mating PVs must legally replay with python-chess to the expected winner and not cross a prior rule-draw terminal. An incomplete/censored measurement is never a mate miss.

Recheck unmodified c9578b6 vs feature-off current builds for search, clock, virtual-clock and UCI packs. For the 37 rows, list every move change and every |score delta| >300 cp versus pawn-only; distinguish mate-class changes. Repeat hist-g11_20 at depths 6..12.

Speed: the ten fixed IDs in plan.json, all at depth 11; one untimed warmup per variant, four alternating pawn/guard and guard/pawn repeats per threshold. No games, no Elo inference, report startup/noise and node differences.

No threshold will be selected using only fewer nodes. A 3.1 candidate must remove all delays on both events, introduce no delayed or missing event versus off, and not worsen any of the original ten delayed PV rows versus pawn-only. All evidence is reported, including rejection.
