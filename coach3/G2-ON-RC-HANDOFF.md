# G2 on frozen 3.1 RC

## Current G2 Experiment Branch - HOLD

This is codex/coach3.2-g2, NOT the frozen RC or release-prep branch. Base dca6839392a6521b7975cacc4c9b3629dd5a624d. See G2-ON-RC-HANDOFF.md and results/g2-on-rc/REPORT.md.

Only G2 medium is added, off by default. Full tests 215 off / 219 on / 209 plain parity passed. Current RC pack output is byte-identical with the feature off: 37 search / 815 clock / 280 virtual clock / 327 UCI commands plus RC57 at requested depth10. Exact counts and any unresolved older shorthand are documented, not relabelled.

Pack CI 50341651910 is green. Artifact coach32-g2-pack contains the two PGO v3 engines and held 1500-game scripts (10+0.1 and60+0.6; Hash16, concurrency18 like KS). Exactly 20 CI smoke games ran: candidate 7 wins, 3 draws, 10 losses; no time losses/crashes/illegal moves. This is NOT a strength acceptance result.

Do not start a real pack until Sir's KS60 passes. Do not change RC/main/codex/coach-3.0/v3.0.0 or create a tag/release/merge. Do not resume the historical continuous goal below. The separate release-prep branch contains no G2.

