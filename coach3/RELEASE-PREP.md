# Coach 3.1 Release Preparation - HOLD

Frozen RC base: dca6839392a6521b7975cacc4c9b3629dd5a624d. This branch is codex/coach3.1-release-prep only. No changes to RC/main/codex/coach-3.0/v3.0.0; no merge, tag or release is authorized yet.

Version-only changes: package/lock 3.0.0 -> 3.1.0. Both UCI identities derive from CARGO_PKG_VERSION; the independent foundation's identity test is updated from Coach 3.0.0 to Coach 3.1.0. Playing defaults remain RC KS-on/pawn correction, TimeManagerV2 off, OpeningVariety unchanged. No G2 or non-pawn history.

## Before Publishing

1. Sir's KS 60+0.6 pack must PASS (>50%) across exactly 1,500 games. Record its W-D-L, rounded score and Elo/error margin.
2. Sir must explicitly say to tag/publish 3.1.0. A passing score by itself is not authorization.
3. Require the release-prep build/test workflow at the current branch head to be green. Download its coach31-release-ready artifact. Keep all files together.
4. Use Windows with Python and authenticated GitHub CLI (gh). The prepared PGO exe, manifest and source commit must match. Never substitute an exe from the G2 experiment.
5. Do not edit the three-placeholder note template in the downloaded artifact. The publisher fills those three KS60 fields from the actual supplied result without changing source files.

## One Future Publication Command

From the extracted artifact folder, run publish.py with the actual --wins, --draws, --losses, --score and --elo values, plus --publish --sir-approved. --elo uses the format "estimate +/- margin".

Without --publish it prints a plan and rendered notes only. --check verifies the local artifact/UCI identity without remote access. --self-test exercises pure guards with synthetic data and no tag/release writes.

Only after BOTH flags, the script verifies exact green CI/source/branch head, executable and note-template SHA-256, UCI 3.1.0 identity, 1,500 games and >50% score consistent with W-D-L. Then it creates annotated v3.1.0 at the manifest's exact source commit and the GitHub release with the PGO exe. It never pushes/merges a branch, moves an existing tag or overwrites an existing release. If a prior attempt created only the correct tag, it can resume the release step. If anything else changed, stop and rebuild/review.

The CI workflow has contents:read only and never invokes --publish or --sir-approved. Preparing or checking the artifact is not publishing it.

The future release also attaches the engine and cozy-chess licence notices. CI runs eight pure publisher safety tests, with no network writes, before checking the prepared artifact. No source version/evaluation tuning is bundled with this preparation.
