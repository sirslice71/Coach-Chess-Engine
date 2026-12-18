# G2 Match Pack and end-e10 Reference

## end-e10
FEN: `3k1b2/6p1/pp6/r2p4/6b1/8/1K6/8 w - - 0 36`

Latest stable [Stockfish 19](https://github.com/official-stockfish/Stockfish/releases/tag/sf_19), Threads 1, Hash 64 MB, depth 30, no local Syzygy path: **White is mated in 9** (not a centipawn score). The complete legal PV ends in checkmate:
```text
36. Kc1 Bc5 37. Kd2 g5 38. Kc3 Bf5 39. Kd2 g4 40. Kc3 g3 41. Kb3 Ra3+ 42. Kb2 g2 43. Kc1 Ra2 44. Kd1 g1=Q#
```

**Plain words:** neither pawn-only -2129 nor G2 -2716 has a meaningful numerical distance to a mate score. G2 is more pessimistic, consistent with a hopeless position, but the extra -587 cp is not evidence by itself that G2 is more accurate or stronger. At depth 8 both Coach variants report finite losses; the deeper reference reports forced mate. Stockfish's root move is b2c1; both Coach depth-8 rows played b2c3.

There are **9 pieces**, so the requested 7-piece Lichess Syzygy lookup is not applicable; no query was sent. Full depth, node count, UCI/SAN PV, terminal FEN, release/binary hashes and tablebase eligibility are in results/end-e10.json. No piece was removed to force a different position into the tablebase.

## Download
Green CI: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50244031557

Pack artifact: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50244031557/artifacts/17204195403

The artifact contains **coach3-mateguard-pack.zip**. Extract that included zip into its own folder, then use:
- RUN_MATEGUARD_PACK_10s.cmd: 10+0.1.
- RUN_MATEGUARD_PACK_60s.cmd: 60+0.6.

Both launchers set concurrency **4**. The pack uses the existing fastchess.exe and 8moves_v3.pgn discovery/prompt workflow from prior Coach packs; those external tools/data are not bundled. The runner requests explicit fastchess-format pentanomial output. A two-game clock check precedes the actual local run and waits for Enter. Actual full matches use 750 paired starts / 1,500 games, Hash16, OpeningVariety=false and TimeManagerV2=false for both engines, with auto-resume and PGN/log/summary output under matches/.

Engine A: coach3-g2-v3.exe, pinned source **e42696937ad5dcb3ccb85b79022ccf6de9a0defb**, --no-default-features --features corrhist-mateguard-medium. Rust1.100.1, PGO x86-64-v3, no PEXT, release training depth9 using exactly the existing helper's 37 search jobs +24 UCI opening searches.
Engine B: coach3-pawn-v3.0.0.exe, exact published v3.0.0 binary at **c9578b6a66c74c3d269db01d9be2b978589b0379**, pawn correction, same Rust/PGO/CPU settings. B was not rebuilt or altered; its SHA-256 matches the published release.
Both UCI handshakes report version3.0.0. The wrapper names, not the unchanged engine IDs, distinguish A from B.

SHA-256:
```text
Inner pack zip: 4fc94f43681c64832e98ea26e669bd97f5bed91c0e233ada1d5179181d8d4bc4
Engine A:      879fd368e452cbc676bf215b60729645483335206e786fce79a85efc10d242de
Engine B:      a267103d6e24d897752f3880c779f33ca82c9ab849a8f510afc99c9382b35e67
```
The CI artifact's outer download zip has a different hash from the included pack zip. MANIFEST.json and G2-BUILD.json inside the pack preserve exact binary provenance. MIT notices for Coach and cozy-chess are included.

## Smoke Only
Exactly **20 games at10+0.1, concurrency4**, ten paired book starts:
- G2: **7 wins, 6 draws, 7 losses (50%)**.
- Pentanomial: **[0,4,4,0,2]**, summing to10 pairs and10 candidate points.
- **0 time losses, 0 crashes, 0 illegal moves**; all20 PGNs legally replay and each opening is played with both colours.
- Elapsed **104.1 seconds**; fastchess v1.8.3-alpha. Book and manager hashes plus result details are in results/smoke.json.
- Candidate PGO versus ordinary x86-64-v3 output: byte-identical on37 search,815 clock and280 virtual-clock rows. UCI startup and PowerShell launcher syntax/defaults also pass.
- The real750-pair launchers were never executed in CI. The smoke's50% is not a near-miss verdict or a retest trigger: the pass rule applies at1,500 games only.

Planning time at concurrency4: roughly **2-4 hours** at10+0.1 and **12-24 hours** at60+0.6. Straight-line extrapolation from the smoke is 2.17 and 13.01 hours; game lengths and PC load vary, so allow headroom.

Local pass rule is unchanged: **over50% PASS;48-50% NEAR MISS with one retest;under48% REJECT**. No automatic full run or retest is started.

## Scope and Provenance
Pack workflow source: b2cfb0d699876c610138b0ad4c5ea65268731632; it descends from the prior diagnostic report commit without changing engine source. The engine is built from e426969, not from mutable core or main. No engine/default/version/tag/release change or protected-branch write was made.

Reference job: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50244031557/job/154963213211
PGO build/20-game smoke/pack job: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50244031557/job/154963213014
Smoke PGNs, command, trace log and binary manifests: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50244031557/artifacts/17203317024
