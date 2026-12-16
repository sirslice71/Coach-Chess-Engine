# Bootstrap Evidence

Historical bootstrap record. The current successor reference is now
[released Coach 2.0.0](COACH2-SUCCESSOR-BASELINE.md); this file does not
claim parity with it or describe the latest experimental candidate.

Date: 2026-12-14. Development identity: Coach 3.0.0-dev.1.
CPU: Intel Core i7-12700. Compiler: rustc 1.100.1, Windows x86-64 MSVC.
Local repository branch: codex/bootstrap. The bootstrap was preserved as local
commit dde6c49 before the first optimization experiment. No remote publication.

This is a new engine/search/evaluation around the credited MIT cozy-chess
bitboard library. It is not a Coach 2.0 port, Reckless fork, or rated release.

## Correctness Gate

This section records the committed bootstrap, not the later cached-ordering
candidate. See [MILESTONE-1.md](MILESTONE-1.md) for subsequent work.

Run `scripts/verify.ps1`: rustfmt check, Clippy with warnings denied, all
release-mode tests, and a standalone release build. No tests are waived.
Final result: **34 passed, 0 failed, 0 ignored**, in both portable and
native/PEXT configurations. Rustfmt and strict Clippy pass. Tests are split
into 11 core, 9 search, 12 UCI/process, and 2 benchmark checks.
Coverage includes six reference perft cases, bitboard/FEN/hash identity,
special moves, reversible position history, repetition, mate/rule-50 handling,
TT mate normalization, legal root/PV filtering, UCI lifecycle/limits, and
benchmark output structure. CPU-optimized PEXT tests are checked separately.
Full logs are in ignored artifacts/; they are not substitutes for rerunning
the gate after changing code.

## First Timing Snapshots

Settings: one search thread, requested Hash 32 MB, fixed search depth 5,
fresh search state per position, no book, no clock cutoff. Perft uses bulk
leaf counting. Search timings exclude allocation of each fresh hash table;
they are search-core timings, not GUI/process startup wall time. The two
builds are:

- Portable: `cargo build --release --locked`.
- Local native/PEXT: `RUSTFLAGS="-C target-cpu=native"` and
  `cargo build --release --locked --features pext`.

| Position | Search Nodes, Both Builds | Best Move | Score cp | Portable ms | Native/PEXT ms |
|---|---:|---|---:|---:|---:|
| startpos | 104778 | b1c3 | 10 | 190.853 | 166.020 |
| kiwipete | 1215963 | d5e6 | -3 | 2624.884 | 2543.539 |
| rook-ending | 9799 | b4f4 | 106 | 11.032 | 8.873 |
| promotions | 60378 | c4c5 | -543 | 134.833 | 109.090 |
| underpromotions | 71633 | d7c8q | 601 | 122.025 | 107.725 |
| middlegame | 687939 | c3d5 | 14 | 2176.043 | 1786.554 |
| Total | 2150490 | - | - | 5259.670 | 4721.801 |

Scores are side-to-move-relative. All six perft reference counts also match
between builds, covering 16,046,250 total leaf nodes. The complete 12-row
fingerprint (kind, position, depth, nodes, bestmove, score) is identical.

The observed total search-time ratio is 1.114x. **One sequential pass is not
statistically reliable speed evidence**: cache/frequency/background load
and compiler changes are not isolated. Native and PEXT were changed together,
so this does not attribute the difference to PEXT alone. Perft throughput is
not search throughput; no timing comparison against Coach 2.0 or Stockfish
was performed. No strength matches or Elo estimates were run.

Original snapshots, including their own executable hashes:

- artifacts/bench-20261214-183753.tsv and .json (portable).
- artifacts/bench-20261214-183943.tsv and .json (native/PEXT).

A later portable rerun, artifacts/bench-20261214-184432.tsv/.json, used the
same executable SHA256 and identical search fingerprint but took 4826.488 ms
total, much closer to the earlier native run. That variation reinforces why
the first 1.114x snapshot must not be advertised as a reliable gain. The later
metadata also records the final portable build flags through last-build.json.

Compare with:

```powershell
.\scripts\compare-bench.ps1 `
    -Reference artifacts\bench-20261214-183753.tsv `
    -Candidate artifacts\bench-20261214-183943.tsv
```

Future baseline work should repeat alternating builds/runs, record build
metadata, test on independent positions, and match-test strength separately.
The normal portable build is left as target/release/coach.exe after validation.

## Deliberate Limits

The bootstrap has no LMR, null move, futility/SEE pruning, advanced history,
NNUE, parallel search, tablebases, Chess960, MultiPV, or strength calibration.
It uses board copy/make and a history-specific TT key that favors draw-rule
correctness over hit rate. Evaluation recomputes its small tapered feature
set. These are explicit next profiling/experiment targets, not claimed solved
problems. Do not promote this prototype on the basis of depth or perft NPS.
