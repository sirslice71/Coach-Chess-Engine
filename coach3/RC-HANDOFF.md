# Coach 3.1 RC - HOLD

## Current Branch Override - 2026-12-18

This is **codex/coach3.1-rc**, a scoped release-candidate HOLD branch from c9578b6a66c74c3d269db01d9be2b978589b0379, not authorization to continue work on codex/coach-3.0. The historical instructions below are retained only as prior-project context.

Default: released pawn correction + original bbfcf84 king safety ON. TimeManagerV2 OFF; OpeningVariety unchanged. No NPH, no G2. Full suites pass: default 215 / pawn-only 209 / plain-parity 209 / bare 146. No numerical snapshot refreshes. Exact original KS pack parity at requested depth 10: 37 corpus + 20 STS rows, identical moves/scores/nodes/PVs, with additional ordinary/PGO and explicit-off checks.

Verified engine source 218fe81a824c5afd5afe1f7da41641503592d691. Full tests CI 50322041341; Windows verify + PGO CI 50323048650. See [RC report](results/rc/REPORT.md), [raw summary](results/rc/summary.json), [snapshot changes](results/rc/SNAPSHOT-CHANGES.md) and [draft notes](Coach-3.1.0-release-notes-DRAFT.md).

HOLD: require KS 60+0.6 PASS plus Sir's explicit tag authorization. No tags, release, protected-branch changes or version promotion. Do not launch matches, resume continuous improvement, merge experiments or treat STS as an acceptance gate. Version metadata remains at base 3.0.0 pending authorized release preparation.

