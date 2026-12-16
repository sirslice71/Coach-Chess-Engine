# Muse Reference Lab Checkpoint 2

Received/read 2026-12-16 (Claude takeover). Archive SHA256: 0a4776ed3fb570e33e0b82ab235b6fe33b529e9d7f288011a8b9515f1bed6c6e.
Base: v2.0.0 / efc9907e55ab2f4550b71d1cc767c6eb3c0932dd. Reference data only; no strength claims.
[File hashes](evidence/muse-reference-lab2-20261216.json).

## What Was Checked Here

Unpacked to a scratch directory outside the repository and read the two notes (03 search/draw/clock, 04 VM smoke and PC pack) and the small summary files. Not done: applying lab_403bd57.patch, running vm_smoke.sh or tally.py, or replaying the jsonl exports. Nothing from the archive is committed except these hashes and the notes below.

## Muse Reports (Unverified Here)

- Search switches: in the released 2.0.0 search, null move, LMR, reverse futility pruning, check extension and aspiration windows have no rollback switch; Coach has no `go nodes`, so switch effects were measured by depth.
- Draw rules: isRuleDraw (threefold or halfmove clock >= 100) is checked before mate detection, so a mate delivered on the 100th half-move scores as a draw; search has no insufficient-material knowledge; stalemate scores 0.
- Clock: Muse's allocateMoveTime model matched the engine on 4000 grid points; soft limit is 0.55 x (allocation - 5) ms; movetime stops at movetime - overhead - 5 ms; mate-found stop at depth 2*ceil(n/2)+2; best-move stability rescales the soft limit by 0.6 to 1.3; cold-JIT first-move overrun noted.
- VM smoke: all3 shadow build vs v2.0.0 scored +77 -75 =48. Muse labels it a smoke check, not strength evidence. A PC run pack was prepared, not sent.

## Use In Coach3

These notes are inputs for the search, draw-rule and clock steps. Each behaviour above is re-derived from the pinned v2.0.0 source and tested in Rust before it is relied on. The released quirks (draw before mate on the 100th half-move, no insufficient-material draw in search) are compatibility facts to reproduce or to change only as separately reported candidates. The VM smoke result is not used as evidence for any default.
