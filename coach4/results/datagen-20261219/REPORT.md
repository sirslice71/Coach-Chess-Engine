# Coach 4 Datagen: Verified Pipeline, Not A Training/Strength Result

Branch codex/coach4-datagen; started from the latest coach4/nnue at task start:
409a123e949b1f12552f4919730d7ff69c12c91e.
Verified code commit: e1cd67b01e5eaf634ee7915a042c5c4298cc52e0.
CI 50566534497 SUCCESS on Windows and Linux:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50566534497

## Delivered

Rust coach4-datagen (feature coach4-datagen) uses the net selected by BEST_NET.txt.
Each game: random legal 16-ply opening from8moves_v3 +4..8 random legal plies,
fixed-node Coach self-play (default 5000 visits including quiescence).
18 workers default; no36-way search oversubscription.
Per worker: one persistent Stockfish subprocess, Threads 1, Hash 16,
newgame+clearTT per position, go nodes50000 by default.
Game result and Coach/SF scores are White-relative in the sidecar.
Quiet filters, mate skips, high-cp filtering and bounded heuristic adjudication
are documented in coach4/datagen/README.md. Unresolved caps are NOT labelled draws.
Optional disagreement>=200 cp duplicates the target exactly twice, never unbounded.
Unique/weighted counts, game counts, histogram and positions/hour are emitted.
Exact loaded network bytes are kept in net.snapshot.bin with each local dataset.
Failed runs retain INCOMPLETE; trainer adapter rejects them.

Output: Bullet text FEN | SF_cp_white | result_white, plus scores/games TSV.
Reason: available sfbinpack writer is GPL-3.0; no new GPL link in the MIT engine.
The trainer --text path uses pinned MIT bulletformat 1.8.0 and streams into
temporary block-shuffled32-byte records (32 MB shuffle buffer), then direct loader.
Existing sfbinpack training path is unchanged.

## Checks

On EACH platform:217 full default tests,234 full datagen-build tests,0 failed/ignored;
Rust formatting and strict Clippy passed. Seven new datagen tests include:
actual Bullet parser/board/score/result round trip for both colours, sample filters,
hard-node enforcement/recovery, legal self-play, teacher score parsing, invalid input,
and the actual trainer staging/cleanup module (tested without GPU).
Windows launcher PowerShell syntax passed.

Each platform ran exactly 2 games,2 workers,5000 Coach nodes and50000teacher nodes.
Teacher was Stockfish 17.1. Synthetic repository material net, NOT Sir's trained net.
CI-only draw adjudication (start 32,8 plies,1999 cp band) keeps smoke bounded.
Every game and sampled move was independently replayed with python-chess;
checks cover previous tactical move, checks/promotion/capture/castling filters,
node limits, White-relative result, duplicate counts and score-file consistency.
BEST_NET test includes UTF8BOM, quoted relative net path with spaces and pack metadata.
No Stockfish child processes remained after completion.

| Platform | Unique positions | Weighted rows | End-to-end seconds | Unique positions/hour |
|---|---:|---:|---:|---:|
| Windows |6|12|30.861425|699.90|
| Linux |6|12|17.785325|1214.48|

These rates include net/book loading and startup. Tiny samples, different hosted
machines,2 workers and synthetic net: NOT a sustained18worker/i7-12700 forecast.
Previous green compatibility run 50565818419 measured1451.51 Windows/1197.40 Linux;
retain that variability, do not present the faster result as an optimization.
No production dataset generation, CUDA training, GPU validation or Elo test was run.
The text adapter itself is exercised through actual Bullet types; the full CUDA
trainer build/run remains on Sir's PC (existing CUDA setup).

## Ready-To-Run CMD Commands

Use Command Prompt (cmd.exe). The CMD wrappers invoke PowerShell internally;
do not paste PowerShell pipelines into CMD. Defaults: 18 workers, current real
BEST_NET, Stockfish 19, 5000 Coach nodes, 50000 teacher nodes, Hash 16,
disagreement weighting ON at 200 cp, and the shared annotated PGN.

Update the existing separate worktree (does not switch or modify G:\coach4):
```cmd
cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen
```

Copy the opening book once (preserves an existing destination):
```cmd
cd /d G:\coach4-datagen && coach4\pack\COPY_DATAGEN_BOOK.cmd
```

Five-minute active-window benchmark using the real BEST_NET and 18 workers:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN_BENCH.cmd
```

Thirty-minute generation, or 1000000 cumulative unique positions:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30 -MaxPositions 1000000
```

Resume the latest checkpointed dataset for another 30 minutes, same total cap:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RESUME_LATEST.cmd -Minutes 30 -MaxPositions 1000000
```

New run without disagreement duplication:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30 -NoWeight
```

Defaults use G:\nnue-data, BEST_NET at G:\coach4\coach4\pack\BEST_NET.txt,
and PGN at G:\nnue-data\selfplay\coach-selfplay.pgn. The book helper searches
the data directory, Downloads, the separate pack and the original BEST_NET pack.
Resume inherits saved weights and threshold unless explicitly supplied; incompatible
explicit changes are rejected. Changing BEST_NET bytes also refuses resume.
Limits and worker count may change. No limits means 1000 new games; timed runs
have no implicit game cap. In-flight work may exceed the requested limit.

These are current SF19 launcher commands; the historical smoke above used SF17.1.
Only codex/coach4-datagen was pushed. No merge, tag, release or changes to
coach4/nnue, coach4/search-tune, coach4/clock-lead. Shared search edits are solely
the datagen-feature-gated node budget. Report/checks commits after the verified
source contain evidence only, not engine/trainer changes.
