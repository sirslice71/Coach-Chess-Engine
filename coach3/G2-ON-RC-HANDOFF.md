# G2 on Frozen RC

## Current G2 Pack Checkpoint - 2026-12-18

Branch: codex/coach3.2-g2 only. Frozen control RC: dca6839392a6521b7975cacc4c9b3629dd5a624d (pawn correction and KingSafety ON). Only G2 medium is added, OFF by default; candidate binary enables it. No default or protected-branch changes.

Sir explicitly approved the current 37 search / 815 clock / 280 virtual-clock / 327 UCI-command / RC57 gate. Older Muse 110/16/18 fixtures are NOT required for this pack; Sir reports validation in Muse report 20 and Muse will rerun them if this becomes a 3.2 candidate.

Fresh proof [50354700170](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50354700170), source 545db6fa1d36891ea8649f842df57504d98b80e1: feature-OFF, KS-ON vs unmodified RC dca6839, all five complete outputs byte-identical. Explicit bestmove/score/nodes/PV paired comparisons: 37 search rows and RC57, zero differences. Guard absent from compiled feature list; pawn correction and KS present in both. Full unfiltered tests [50338989776](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50338989776): 215 off / 219 on / 209 plain parity; fmt and Clippy green.

**Use final artifact [coach32-g2-10s-pack](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50355775234/artifacts/17254025563)** from green [50355775234](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50355775234), packaging source 44bc2dae2ee3630f736d5e02bec634c9a251153d. It supersedes the old held ZIP and its obsolete missing-Muse gate. Inner ZIP SHA-256: f46570427edc247e19d42d2e3e8808dcd352372ead251af97b9fd46d029d3c11.

Extract into a fresh folder. Run RUN_G32_G2_PACK_10s.cmd only after Sir's KS 60+0.6 PASS. 1,500 games / 750 colour-reversed opening pairs, 10+0.1, Hash16, concurrency18 like KS, fastchess and the pinned 8moves_v3 book reused from the PC. Both engines PGO x86-64-v3, KingSafety=true, TimeManagerV2=false, OpeningVariety=false. Launcher retains KS60PASS confirmation, engine/book hashes, resume and pentanomial output. Expected 30-90 minutes, hardware-dependent. Candidate acceptance: >50% pass; 48-50% one retest; <48% reject.

Existing smoke [50341651910](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50341651910): 20 games at 10+0.1, concurrency4, 10 paired starts; candidate **7 wins / 3 draws / 10 losses (42.5%)**, zero time losses/crashes/illegal moves. Legal replay and pairing passed. Startup/completion evidence only, not strength acceptance. Final packaging verified the same engine hashes; no rebuild, smoke reroll or real 1,500-game run.

No tag/release/merge. Do not touch main, codex/coach-3.0, v3.0.0, frozen RC or release-prep. The verified 3.1 kit is unchanged and remains on HOLD. Historical instructions below do not authorize continuous work.

