# G2 on Frozen 3.1 RC: Pack Ready, Awaiting KS60 PASS

## Current G2 Pack Checkpoint - 2026-12-18

Branch: codex/coach3.2-g2 only. Frozen control RC: dca6839392a6521b7975cacc4c9b3629dd5a624d (pawn correction and KingSafety ON). Only G2 medium is added, OFF by default; candidate binary enables it. No default or protected-branch changes.

Sir explicitly approved the current 37 search / 815 clock / 280 virtual-clock / 327 UCI-command / RC57 gate. Older Muse 110/16/18 fixtures are NOT required for this pack; Sir reports validation in Muse report 20 and Muse will rerun them if this becomes a 3.2 candidate.

Fresh proof [50354700170](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50354700170), source 545db6fa1d36891ea8649f842df57504d98b80e1: feature-OFF, KS-ON vs unmodified RC dca6839, all five complete outputs byte-identical. Explicit bestmove/score/nodes/PV paired comparisons: 37 search rows and RC57, zero differences. Guard absent from compiled feature list; pawn correction and KS present in both. Full unfiltered tests [50338989776](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50338989776): 215 off / 219 on / 209 plain parity; fmt and Clippy green.

**Use final artifact [coach32-g2-10s-pack](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50355775234/artifacts/17254025563)** from green [50355775234](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50355775234), packaging source 44bc2dae2ee3630f736d5e02bec634c9a251153d. It supersedes the old held ZIP and its obsolete missing-Muse gate. Inner ZIP SHA-256: f46570427edc247e19d42d2e3e8808dcd352372ead251af97b9fd46d029d3c11.

Extract into a fresh folder. Run RUN_G32_G2_PACK_10s.cmd only after Sir's KS 60+0.6 PASS. 1,500 games / 750 colour-reversed opening pairs, 10+0.1, Hash16, concurrency18 like KS, fastchess and the pinned 8moves_v3 book reused from the PC. Both engines PGO x86-64-v3, KingSafety=true, TimeManagerV2=false, OpeningVariety=false. Launcher retains KS60PASS confirmation, engine/book hashes, resume and pentanomial output. Expected 30-90 minutes, hardware-dependent. Candidate acceptance: >50% pass; 48-50% one retest; <48% reject.

Existing smoke [50341651910](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50341651910): 20 games at 10+0.1, concurrency4, 10 paired starts; candidate **7 wins / 3 draws / 10 losses (42.5%)**, zero time losses/crashes/illegal moves. Legal replay and pairing passed. Startup/completion evidence only, not strength acceptance. Final packaging verified the same engine hashes; no rebuild, smoke reroll or real 1,500-game run.

No tag/release/merge. Do not touch main, codex/coach-3.0, v3.0.0, frozen RC or release-prep. The verified 3.1 kit is unchanged and remains on HOLD. Historical instructions below do not authorize continuous work.


## Guard And Build Provenance

Runtime source e8d50073c4f57a50fe05fe0172d1777bb70809b2 ports only medium guard from e42696937ad5dcb3ccb85b79022ccf6de9a0defb:
skip APPLYING pawn correction when abs(raw)>=1500 cp OR total non-pawn material<=1500 cp.
Material counts both colours: N300/B310/R500/Q900, excluding pawns/kings. Learning unchanged; raw includes RC KS. No non-pawn correction or other guard preset.

Original PGO build source 47bb4b36deeb0a382cafaa6350153475534ce08c, CI50341651910. Rust1.100.1, PGO x86-64-v3, depth9 training, no PEXT. Ordinary vs PGO output matched 37/815/280 for both engines; extra guard-off PGO matched frozen RC PGO on those packs. No runtime/Cargo/build_pgo changes between original build source and new proof source.

Candidate coach32-g2-v3.exe SHA-256:
56a0e28cd489d217c0b84165fad020acb477ae4877f1e9b4542ae04e9ba28342
Control coach31-rc-v3.exe SHA-256:
146313de7adb99037c2e81c3d2b5404f87e450512c1f3f5c6615f59ba2d2f724
Book 8moves_v3.pgn SHA-256:
5835239f88cc2c7511b177c32392a69f3ede21819cf0616f80a7f907cd21d17e

Engine identity remains base3.0.0; labels, feature manifests and hashes distinguish experiments; not a release/version promotion.

## Evidence Files

- required37-and-rc57-proof.json: compiled features, summary and every paired bestmove/score/nodes/PV row. Search37 score is White-relative; UCI RC57 score is side-to-move cp/mate.
- disabled-parity.json: complete pack input/output hashes and byte comparisons; run50354700170 authoritative.
- final-10s-pack.json: final CI artifact, hashes and no-new-games provenance.
- smoke-summary.json: original smoke, not rerun.
- pending-muse-fixtures.json: historical fixture hashes; explicitly not required for this pack per Sir.
- RELEASE-NOTES-HASH-CONTRACT.md: separate unchanged 3.1 kit note-flow verification.

Earlier missing-Muse hold artifact50348752153 is superseded. No claims of independently running Muse report20 or the older 110/16/18 fixtures are made.
