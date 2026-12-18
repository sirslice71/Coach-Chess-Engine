# Coach 3.0.0 Release Plan

The user approved the tag on 2026-12-18 ("Tag 3.0"). TimeManagerV2 scored 48.63% in its 60+0.6 retest, so it stays off and 3.0 ships without it. The version is now 3.0.0; the tag goes on that commit once CI passes. A GitHub release with binaries is still the user's call.

## What 3.0 is

The user's decision (2026-12-18): Coach 3.0 is basically the Rust port of released Coach 2.0.0. It ships once the 60+0.6 TimeManagerV2 retest finishes.

- **In:** the Coach 2.0.0 port (evaluation, search, clock policy, UCI, OpeningVariety and the approved draw-policy fixes) and pawn correction history, standard in the match build after it passed its 1,500-game pack (51.93%).
- **In only if its retest passes (above 50% at 60+0.6):** TimeManagerV2, which would then be turned on by default. If the retest does not pass, 3.0 ships with it present but off, as it is now.
- **Out of 3.0** (each stays off by default on its own branch, a candidate for 3.1): KingSafety (claude/coach3-king-safety), NonPawnCorrHist (claude/coach3-nonpawn), ClockUse (claude/coach3-clock-use). NNUE is Coach 4.0.

## Proposed tag and release

Follows the v2.0.0 pattern (tag v2.0.0, release "Coach 2.0.0", an exe plus a .sha256 file).

- Tag `v3.0.0` on branch codex/coach-3.0, at the commit whose CI run builds the release binaries.
- Release name "Coach 3.0.0".
- Assets: `Coach-3.0.0-x86-64-v3.exe` (PGO match build, AVX2 PCs from about 2013 on), `Coach-3.0.0-x86-64-v2.exe` (PGO match build for older PCs), each with a `.sha256` file, plus a README.txt with the UCI options and the cozy-chess MIT notice.
- `main` and Coach 2.0 are not changed. The release only adds the tag and its assets.

## Steps once the user says OK

1. Record the 60+0.6 result in the ledger. If TimeManagerV2 passed and the user agrees, change its default to on, with tests and a CI run.
2. Change the version from 3.0.0-dev.1 to 3.0.0 in Cargo.toml and Cargo.lock, and the expected `id name` lines (tests/uci.rs for the native engine; the port prints "Coach3 <version> (Coach2 port)"). Update README.md so it no longer calls this a bootstrap, and state the measured results (correction history pack, TimeManagerV2 result) without other strength claims.
3. Add the x86-64-v2 match build to the CI pack step, so one green run gives both release binaries.
4. Push, wait for Coach 3 Correctness to pass, then tag that commit and create the release with that run's binaries, after the user's final yes on the tag name and assets.

## Open points for the user

- Tag name `v3.0.0` and release name "Coach 3.0.0", or other names.
- Which binaries to attach (v3 only, or v3 and v2).
- Whether the UCI name should read "Coach 3.0.0" (proposed) or keep "(Coach2 port)" in the `id name` line.
