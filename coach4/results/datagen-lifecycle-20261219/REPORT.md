# Datagen Lifecycle, SF19 And PGN: Verified

Only codex/coach4-datagen was pushed. Verified code:
20959ea5fa43256b37fd036578bc07358bf27d81.
CI 50572366057 SUCCESS:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50572366057
No merge, tag, release or pushes to coach4/nnue, coach4/search-tune, coach4/clock-lead,
or coach4/dashboard. Subsequent report commits contain evidence only.

## Delivered

- --minutes,--max-positions and Ctrl+C stop NEW dispatch, finish in-flight games,
  labels and PGN analysis, flush and mark COMPLETE. Fatal errors stay INCOMPLETE.
- --bench 5 uses the real selected BEST_NET and default 18
  workers on Sir's PC. The active clock excludes book/net/teacher/PGN warmup.
  Active-window completed positions/hour, games/hour, Coach/SF search latency and
  sampled process-tree CPU are reported; drain has its own duration.
- --resume DIR validates net snapshot SHA-256, teacher name/SHA, book and saved
  policy; appends while keeping counts/IDs and restoring committed file lengths.
  A per-dataset OS lock prevents concurrent writers.
- Persistent full-position Zobrist dedupe across workers/resume. Skips counted.
  Intentional weight 2 duplicates remain training rows, not unique positions.
- Final pasteable summary: counts, hours, rates, histogram, path, net SHA, SF name/SHA,
  search latencies, CPU, PGN path and last global Round.
- SF19 only, independently checked before any game in both launcher and Rust.
  Default -StockfishVersion 19.
  G:\nnue-data\stockfish-19 cache auto-downloads the official Windows x86-64
  universal release and verifies archive digest. The release no longer has
  a separate AVX2 ZIP; universal selects the appropriate CPU implementation.

Official release:
https://github.com/official-stockfish/Stockfish/releases/tag/sf_19

Windows official executable SHA-256 observed in CI:
45bc8e4969147db9c2eb533810637994619bff0eacc81ccfd9854394901bcbd0
Linux executable SHA-256:
0f83d24cc46d2c66c60f16001af5444873bc112b7d028594513426894c12da19

## PGN

Launcher default: G:\nnue-data\selfplay\coach-selfplay.pgn.
Binary --pgn FILE; launcher -Pgn FILE. Every finished game is archived, including
unresolved caps as Result* (not fake draws). Headers include Event Coach selfplay,
Date, Round, White/Black Coach 4.0, NetSHA256, Stockfish, StockfishSHA256, Nodes, SFNodes,
Result, Termination, DatasetId and GameId.

Every move has post-move White-relative sf/coach comments. Actual played-search
scores are reused; missing book/random/final scores get independent analysis.
This does NOT change played moves, but adds work included in the benchmark.
Exact terminal values and mate notation are documented in the README.
python-chess renders SAN and validates each complete game.

Round is reconstructed from the actual existing PGN on startup across new
datasets/resumes. One complete game buffer is appended after a durable journal.
Known DatasetId+GameId entries are not duplicated after a crash/replay.
Committed game prefixes are never rewritten. A torn uncommitted tail is recovered
from its matching journal on restart; foreign/corrupt tails are refused.

Important physical limit: ordinary filesystem append cannot guarantee that no
partial bytes ever exist after abrupt power loss. This implementation guarantees
journalled RECOVERY on restart, not physically atomic multi-sector writes.
Do not edit an active archive. Its .lock/.state.json/.pending.json are owned sidecars.

## Tests

On EACH Windows/Linux platform:
- 217 full default tests and 241 full datagen-build tests,0 failures/ignored.
- Strict all-target Clippy, Rust formatting, locked dependency and launcher syntax gates.
- Legal self-play and actual Bullet parser/adapter round trips.
- Timed and position-cap COMPLETE stops; real SIGINT/Windows Ctrl+Break drains.
- Resume keeps counts/appends, does not restart numbering, and refuses changed net/SF.
- Exclusive locks, persistent dedupe and uncommitted data-tail truncation.
- PGN torn-append recovery preserves prefix and is idempotent.
- Two initial runs (2 games +1 resumed game) parsed as 3 games with rounds 1,2,3.
- All lifecycle runs share one PGN:11 games parsed per platform with rounds 1..11,
  no parser errors and sf/coach comments on EVERY move.
- SF19 names/SHAs are checked against metadata; incorrect teacher fails before games.

The short benchmark test uses a synthetic net,2 workers and1.2 active seconds:
no completed games inside that window, then 2 drained games/6 positions. This is
expected conservative accounting, NOT a throughput estimate. CPU samples and
positive Coach/SF latencies are checked. No 5-minute real-net PC benchmark,
production generation or CUDA training was started by the agent.

## Boundaries

Limits are dispatch thresholds, not hard output truncation: finishing remaining
games can overshoot the position cap/time. --max-positions is cumulative across
resumes; --minutes is per session. An already-reached cap starts no new games.
Bench rates use only work fully committed inside the active window; cumulative
dataset rates include drain. See session fields in checks.json/raw artifacts.

Earlier uncheckpointed SF17.1 datasets are rejected and left unchanged, not mixed
or automatically migrated. Resume applies to checkpointed schema2 SF19 datasets.
A new BEST_NET that differs from the saved snapshot causes a clear refusal.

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

Current helper and should-fix evidence: ../muse36-20261219/REPORT.md.
