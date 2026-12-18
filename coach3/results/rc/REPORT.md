# Coach 3.1 RC Verification - HOLD

This branch is prepared, not released. Ship only if Sir's KS 60+0.6 pack passes and Sir explicitly authorizes tagging. No tag/release/version promotion was performed.

## Scope

- Branch codex/coach3.1-rc, created from c9578b6a66c74c3d269db01d9be2b978589b0379.
- King safety imported from bbfcf8405cce16444084eaf9fc1c2ed73fb43300, not from later candidate branches.
- Cargo playing defaults: coach3-corrhist + coach3-king-safety. Search starts with KingSafety=true; UCI advertises true and supports explicit false.
- TimeManagerV2=false; OpeningVariety=true, unchanged. No NPH or G2 feature/code imported.
- cargo run selects coach2-uci; the independent foundation coach binary remains explicitly available, not the release playing engine. Build the playing candidate with scripts/build_pgo.py --cpu x86-64-v3.
- PGO helper uses explicit --no-default-features plus the intended features, preventing --parity from inheriting the playing defaults.
- Package/UCI version metadata remains 3.0.0 until separately authorized release preparation; this is an RC branch identity, not a published 3.1.0 binary.

## Full Tests

Source 48941b22eec438fd4bf11e441b8d8fe600d2d4c0. No test-name filters. Full command cargo test --release --locked --no-fail-fast, with the feature arguments below, followed by all-target Clippy -D warnings and fmt --check. No failures, ignored tests or filtered tests.

| Build | Feature arguments | Passed |
|---|---|---:|
| Default | none | 215 |
| Pawn-only, KS absent | --no-default-features --features coach3-corrhist | 209 |
| Plain parity | --no-default-features --features coach2-search | 209 |
| Bare foundation | --no-default-features | 146 |

CI: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50322041341 .

Windows scripts/verify.ps1 also passed at 218fe81a824c5afd5afe1f7da41641503592d691: full default tests, fmt, Clippy, build and dry-run match/timing harness guards. No games launched. Its 17 timing cases are synthetic harness tests, not engine strength measurements.

## Released-Output Expectations

**No numerical released-output expectation changed.** The original telemetry score cp 63 remains and passed in default, pawn-only and plain-parity builds. The rejected NPH cp 63/62 guard was not imported.

Every test adaptation from the original KS patch is listed in SNAPSHOT-CHANGES.md: KingSafety advertisement/default false -> true and the corresponding explicit-on comparison/persistence tests; TimeManagerV2 assertion now checks membership rather than penultimate position because KS is advertised after it. TimeManagerV2 still advertises false.

## Exact PGO Equivalence

Source 218fe81a824c5afd5afe1f7da41641503592d691; Rust 1.100.1, PGO x86-64-v3, no PEXT, default build helper arguments (only --cpu x86-64-v3), training depth 9. Hash 16, one thread, OpeningVariety disabled only for probes, fresh ucinewgame per position.

Original KS pack: run 50181314430, source bbfcf8405cce16444084eaf9fc1c2ed73fb43300, SHA-256 e7b9f932ae776b40d707620dd5d3a35a55fe5a5e59925b43c9c942cb95ecae7b. No recompiled replacement control.

RC PGO SHA-256: a018b6d502182e1b140e615b305ac430eadc1d82231ab07b7a12c729c3c3ed2a.

37 original corpus rows (full starting FEN and move history preserved), all requested at depth 10, plus 20 STS positions frozen mechanically before engine probes (first position of all 15 themes, plus position 51 of themes 1/4/7/10/13). The original corpus's committed depths are overridden to 10, not reused as depth-6 checks.

| Comparison | Positions | Move/score/nodes/depth/PV differences |
|---|---:|---:|
| RC default PGO vs original KS pack with KS on | 57 | 0 |
| RC default PGO vs ordinary default build | 57 | 0 |
| RC PGO explicitly KS off vs original KS pack off | 57 | 0 |

All 285 bestmoves and returned PVs were independently replayed with python-chess chess==1.11.2. Every root move and PV move was legal. Scores are UCI side-to-move cp/mate values. Default equality was tested without explicitly enabling KingSafety on the RC; only the old pack received KingSafety=true.

Raw observations: five JSONL files here. summary.json records exact source/binary/input hashes, options and all comparisons. The two binaries have different version identity strings (RC still base 3.0.0, original KS pack 3.0.0-dev.1); those are intentionally not a playing-equivalence field.

PGO and verification CI: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50323048650 .

## Release Hold

- KS 60+0.6 result: **PENDING, Sir is running it**. Record full W-D-L, score, Elo/error margin and the decision.
- Sir's explicit permission to tag: **NOT GIVEN**.
- Non-pawn half weight: **REJECTED** at 60+0.6 (47.7%, -16.0 +/- 14.2 Elo, 1,500 games) after a 49.07% near miss at 10+0.1. That branch is preserved with REJECTED.md and its pending cp 63/62 fix withdrawn; nothing from it is included in this RC.
- STS source/results from run 50247447780 are in the draft release notes. They are diagnostics, not Elo, and do not override the pack rule.
- Do not resume the historical continuous-improvement goal or change protected refs from this handoff. Stop here.
