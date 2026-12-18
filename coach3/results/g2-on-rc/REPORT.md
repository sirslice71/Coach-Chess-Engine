# G2 on the frozen KS-on RC - experimental HOLD

Base RC: dca6839392a6521b7975cacc4c9b3629dd5a624d. Guard source: e42696937ad5dcb3ccb85b79022ccf6de9a0defb. Branch codex/coach3.2-g2 only; RC/main/codex/coach-3.0/v3.0.0 unchanged.

Only corrhist-mateguard-medium is added, OFF by default. It skips APPLYING pawn correction if abs(raw)>=1500 cp OR total non-pawn material<=1500 cp (both colours; N300/B310/R500/Q900; kings/pawns excluded). Learning is unchanged. Here raw includes RC king safety. No other guard presets or non-pawn history were imported.

## Full Tests

Source e8d50073c4f57a50fe05fe0172d1777bb70809b2, CI [50338989776](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50338989776):
- Default, guard absent: 215 passed.
- Defaults + corrhist-mateguard-medium: 219 passed.
- Plain parity (no default features, coach2-search): 209 passed.
- Full unfiltered cargo test, zero failures/filtering; fmt and all-target Clippy -D warnings passed. No numerical snapshot edits or new cfg waivers.

Four guard tests cover raw +/-1500 inclusive boundaries and extremes, non-pawn material counting and inclusive 1500 boundary, and learned-table preservation when applying is skipped.

## Disabled Byte Parity

[50340583601](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50340583601), source ed7e78b1560132a657e3a4be61fca751cc93a716. The public-API virtual-clock driver is a separate Cargo diagnostic crate; neither engine checkout is modified.

| Current checked-in pack | Rows/commands | Result |
|---|---:|---|
| search jobs | 37 | byte-identical |
| clock allocation jobs | 815 | byte-identical |
| virtual-clock searches | 280 | byte-identical |
| complete virtual UCI command stream | 327 | byte-identical |
| RC 37 + 20 STS, requested depth 10, Hash16 | 57 | complete UCI output byte-identical |

Exact file names/input/output SHA-256 are in disabled-parity.json. These are the complete current RC files, not an assertion that an unidentified older shorthand 110/37/16/18 was executed. The historical Muse checkpoint-3 receipt identifies 05/lab05_jobs.tsv (110 rows; SHA-256 bae5e41e65fef9042d7a21b939b7a842515606158ffec32ad1f4dcd530961834), with 05/search_default.tsv and 05/draw_depth.tsv. Only their hashes are committed in coach3/evidence/muse-reference-lab3-20261216.json. Read-only searches did not find local copies. Those exact older checks remain PENDING until Sir supplies the frozen files/ZIP; no set was invented, relabelled or presumed covered.

An initial harness-only failure (50340166531, before comparison) could not link a transitive dependency using hand-invoked rustc; using Cargo for the external driver fixed it. No engine changes were made to repair that harness.

## PGO Pack

[Pack CI 50341651910](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50341651910), source 47bb4b36deeb0a382cafaa6350153475534ce08c. Artifact coach32-g2-pack contains coach32-g2-pack.zip, smoke PGN/logs and build records.

A: RC + G2, coach32-g2-v3.exe, SHA-256 56a0e28cd489d217c0b84165fad020acb477ae4877f1e9b4542ae04e9ba28342.
B: frozen RC default, coach31-rc-v3.exe, SHA-256 146313de7adb99037c2e81c3d2b5404f87e450512c1f3f5c6615f59ba2d2f724.
Both freshly built with Rust 1.100.1, PGO x86-64-v3, training depth9, no PEXT. Ordinary vs PGO output matched on 37/815/280 for both engines. A third feature-OFF PGO build (test-only, not packed) also matched frozen RC PGO byte-for-byte on those packs.

Zip SHA-256: 8ec28be8fe8c27ad3e8b08a0984527c6955f676b629db3d20a173e5d0176aa1b.

Real scripts: RUN_G32_G2_PACK_10s.cmd (10+0.1), RUN_G32_G2_PACK_60s.cmd (60+0.6), 750 paired starts / 1500 games each; fastchess, 8moves_v3, Hash16, concurrency18 like KS pack. KingSafety=true, TimeManagerV2=false, OpeningVariety=false on both. Resume and pentanomial reporting retained. They require KS60PASS confirmation (or explicit -KSPassed) before any real game. Book/fastchess are not redistributed; pinned sources/hashes are in tools/coach32_g2/pins.json.

Pass >50%; 48-50% near miss with ONE retest; <48% reject. The 20-game smoke is not that acceptance test.

## Only 20 Smoke Games

10+0.1, concurrency4, 10 distinct paired starts, candidate W-D-L **7-3-10** (42.5%).
Pentanomial: [1,3,5,0,1].
Zero time losses, crashes or illegal moves; all PGNs were legally replayed. Runtime 124.3s.
This tests startup/completion only, NOT strength. No additional smoke reroll and no real 1500-game run was started.

## Hold

The pack is built and startup-tested but is NOT fully cleared for real use: the exact older Muse 110/16/18 checks still need their frozen fixtures. Complete those checks before a real run, and Sir will run a real pack ONLY if KS passes at 60+0.6. No new default promotion, merge, tag or release. Engine identity stays the frozen RC's base 3.0.0; file labels/commit/hash distinguish this experiment. The separate 3.1 release-prep branch contains no G2 code.

## Latest Held Artifact (Use This, Not The Ungated Original ZIP)

[Metadata-only repack CI 50348752153](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50348752153), artifact `coach32-g2-pack-held`, adds a fail-closed historical-fixture gate to the launchers and README. Engine bytes are SHA-verified unchanged; zero engines were rebuilt and zero additional games were run. The original 20-game smoke remains the only smoke. The pack is **not cleared** until the old Muse fixtures are checked and KS60 passes.

Held inner ZIP SHA-256: `c73023e9bfe721f793030c6c34fa760968b5168ec557506260810a3f82ef5005`.
