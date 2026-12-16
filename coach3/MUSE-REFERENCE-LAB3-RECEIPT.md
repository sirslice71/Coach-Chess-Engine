# Muse Reference Lab Checkpoint 3

Received/read 2026-12-16 (Claude takeover). Archive SHA256: ed692285cc62b986e1965308914ad8776e5b504400f43a3ef171fdfe53f8ade0.
Base: v2.0.0 / efc9907e55ab2f4550b71d1cc767c6eb3c0932dd. Port under Muse's test: d6071e6 (search) on b4216fa (evaluation).
[File hashes](evidence/muse-reference-lab3-20261216.json). Reference data only; no strength claims.

## What Was Checked Here

Unpacked outside the repository, read 05_rust_port_validation.md, inspected both evaluation mismatch lists and the verify summaries. Muse's own harness scripts were not run. Nothing from the archive is committed except these hashes and this note.

- Evaluation mismatch lists: all 142 entries (22 in eval_mismatches_released.jsonl, 120 in eval_mismatches_sweep.jsonl) carry `rejected: true` and no field difference. They are FENs the Rust board parser (cozy-chess) refuses as unreachable (more than 8 pawns, more promoted pieces than missing pawns, triple check, side not to move in check, and similar). Muse reports 436/436 accepted corpus rows and 58,092/58,092 accepted sweep positions exact. Confirmed here that one of the listed FENs is refused by `coach2-search-lab` with InvalidBoard. No evaluation fix is needed.
- Search: Muse's 110-job set (lab05_jobs.tsv) was re-exported here with this branch's own `scripts/coach2_search_reference.mjs` from the pinned efc9907 checkout and checked with `scripts/verify_coach2_search.py` against the local build: 110/110 PASS, 2,554,033 nodes, same counter totals Muse reported.

## Muse Findings To Carry Forward

- FEN boundary: released JS evaluates and searches unreachable FENs that Rust refuses. No game position was affected. A Coach3 UCI that wires this search must either refuse such FENs or document that it differs from 2.0; not decided yet.
- Hash: released UCI default is Hash 256 MB, while the search lab uses the Search class default 32 MB. Node counts differ between the two sizes on 8 of Muse's 16 rows; at matched size they agree. UCI wiring must keep 256 MB.
- Score sign: the lab prints Coach2's internal White-relative score; UCI must print side-to-move scores and `mate N`.
- Draw rules reproduced faithfully (mate on the 100th half-move scores 0, no insufficient-material draw in search). These stay compatibility facts, not fixes.
- Not compared by Muse: timed search, other hash sizes, rollback switches, OpeningVariety.
