# Datagen Lifecycle, SF19 And PGN: Verified

Only codex/coach4-datagen was pushed. Verified code:
20959ea5fa43256b37fd036578bc07358bf27d81.
CI50572366057 SUCCESS:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50572366057
No merge,tag,release or pushes to coach4/nnue,coach4/search-tune,coach4/clock-lead,
or coach4/dashboard. Subsequent report commits contain evidence only.

## Delivered

- --minutes,--max-positions and Ctrl+C stop NEW dispatch,finish in-flight games,
  labels and PGN analysis,flush and mark COMPLETE. Fatal errors stay INCOMPLETE.
- --bench 5 uses the real selected BEST_NET and default18
  workers on Sir's PC. The active clock excludes book/net/teacher/PGN warmup.
  Active-window completed positions/hour,games/hour,Coach/SF search latency and
  sampled process-tree CPU are reported; drain has its own duration.
- --resume DIR validates net snapshot SHA-256,teacher name/SHA,book and saved
  policy; appends while keeping counts/IDs and restoring committed file lengths.
  A per-dataset OS lock prevents concurrent writers.
- Persistent full-position Zobrist dedupe across workers/resume. Skips counted.
  Intentional weight2 duplicates remain training rows,not unique positions.
- Final pasteable summary: counts,hours,rates,histogram,path,net SHA,SF name/SHA,
  search latencies,CPU,PGN path and last global Round.
- SF19 only,independently checked before any game in both launcher and Rust.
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
Binary --pgn FILE; launcher -Pgn FILE. Every finished game is archived,including
unresolved caps as Result* (not fake draws). Headers include Event Coach selfplay,
Date,Round,White/Black Coach4.0,NetSHA256,Stockfish,StockfishSHA256,Nodes,SFNodes,
Result,Termination,DatasetId and GameId.

Every move has post-move White-relative sf/coach comments. Actual played-search
scores are reused; missing book/random/final scores get independent analysis.
This does NOT change played moves,but adds work included in the benchmark.
Exact terminal values and mate notation are documented in the README.
python-chess renders SAN and validates each complete game.

Round is reconstructed from the actual existing PGN on startup across new
datasets/resumes. One complete game buffer is appended after a durable journal.
Known DatasetId+GameId entries are not duplicated after a crash/replay.
Committed game prefixes are never rewritten. A torn uncommitted tail is recovered
from its matching journal on restart; foreign/corrupt tails are refused.

Important physical limit: ordinary filesystem append cannot guarantee that no
partial bytes ever exist after abrupt power loss. This implementation guarantees
journalled RECOVERY on restart,not physically atomic multi-sector writes.
Do not edit an active archive. Its .lock/.state.json/.pending.json are owned sidecars.

## Tests

On EACH Windows/Linux platform:
-217 full default tests and241 full datagen-build tests,0failures/ignored.
-Strict all-target Clippy,Rust formatting,locked dependency and launcher syntax gates.
-Legal self-play and actual Bullet parser/adapter round trips.
-Timed and position-cap COMPLETE stops; real SIGINT/Windows Ctrl+Break drains.
-Resume keeps counts/appends,does not restart numbering,and refuses changed net/SF.
-Exclusive locks,persistent dedupe and uncommitted data-tail truncation.
-PGN torn-append recovery preserves prefix and is idempotent.
-Two initial runs (2games +1resumed game) parsed as3games with rounds1,2,3.
-All lifecycle runs share one PGN:11games parsed per platform with rounds1..11,
  no parser errors and sf/coach comments on EVERY move.
-SF19 names/SHAs are checked against metadata; incorrect teacher fails before games.

The short benchmark test uses a synthetic net,2workers and1.2active seconds:
no completed games inside that window,then2drained games/6positions. This is
expected conservative accounting,NOT a throughput estimate. CPU samples and
positive Coach/SF latencies are checked. No5minute real-net PC benchmark,
production generation or CUDA training was started by the agent.

## Boundaries

Limits are dispatch thresholds,not hard output truncation: finishing remaining
games can overshoot the position cap/time. --max-positions is cumulative across
resumes; --minutes is per session. An already-reached cap starts no new games.
Bench rates use only work fully committed inside the active window; cumulative
dataset rates include drain. See session fields in checks.json/raw artifacts.

Earlier uncheckpointed SF17.1 datasets are rejected and left unchanged,not mixed
or automatically migrated. Resume applies to checkpointed schema2 SF19 datasets.
A new BEST_NET that differs from the saved snapshot causes a clear refusal.

## Ready-To-Run PowerShell

Update the existing separate worktree (no changes to G:\coach4):
```powershell
git -C G:\coach4-datagen pull --ff-only origin codex/coach4-datagen
```

Five-minute benchmark, current real BEST_NET,18workers:
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File G:\coach4-datagen\coach4\pack\run_datagen.ps1 -Repo G:\coach4-datagen -Data G:\nnue-data -BestNet G:\coach4\coach4\pack\BEST_NET.txt -StockfishVersion 19 -Bench 5 -Threads 18 -Pgn G:\nnue-data\selfplay\coach-selfplay.pgn
```
Equivalent shortcut (same defaults):
```powershell
& G:\coach4-datagen\coach4\pack\RUN_DATAGEN_BENCH.cmd
```

Thirty-minute generation, or1million cumulative unique positions, whichever first:
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File G:\coach4-datagen\coach4\pack\run_datagen.ps1 -Repo G:\coach4-datagen -Data G:\nnue-data -BestNet G:\coach4\coach4\pack\BEST_NET.txt -StockfishVersion 19 -Minutes 30 -MaxPositions 1000000 -Threads 18 -Nodes 5000 -SfNodes 50000 -WeightDisagreement -DisagreementCp 200 -Pgn G:\nnue-data\selfplay\coach-selfplay.pgn
```

Resume the latest checkpointed dataset for another30minutes, same1million total cap:
```powershell
$run = Get-ChildItem -LiteralPath G:\nnue-data\selfplay -Directory | Where-Object { (Test-Path -LiteralPath (Join-Path $_.FullName 'metadata.json')) -and (Test-Path -LiteralPath (Join-Path $_.FullName 'checkpoint.json')) } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $run) { throw 'No checkpointed dataset found' }
powershell -NoProfile -ExecutionPolicy Bypass -File G:\coach4-datagen\coach4\pack\run_datagen.ps1 -Repo G:\coach4-datagen -Data G:\nnue-data -BestNet G:\coach4\coach4\pack\BEST_NET.txt -StockfishVersion 19 -Resume $run.FullName -Minutes 30 -MaxPositions 1000000 -Threads 18 -Pgn G:\nnue-data\selfplay\coach-selfplay.pgn
```
Resume inherits saved seed,label budgets,adjudication,weights and book snapshot.
An explicitly different label-policy flag is rejected. Limits/workers may change.
If BEST_NET now names a different net, resume REFUSES; it never silently swaps nets.

No limits means1000new games. Timed/position-limited/bench runs have no implicit
1000-game cap; an explicit -Games or --games remains another stopping condition.
All launcher commands build the Rust binary, locate the book, validate SF19,
and use18workers by default. Data-generation and PGN jobs share the same worker
pool; they do not start36simultaneous CPU searches. Avoid concurrent matches/training
unless lowering -Threads. RTX3080 is for subsequent CUDA training, not generation.



## Optional Book Discovery For The Separate Worktree

If the book is only in the original worktree,copy it once into the data directory:
```powershell
if (-not (Test-Path -LiteralPath G:\nnue-data\8moves_v3.pgn)) {
    $book = Get-ChildItem -LiteralPath G:\coach4,"$env:USERPROFILE\Downloads" -Filter 8moves_v3.pgn -File -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $book) { throw '8moves_v3.pgn not found in the original worktree or Downloads' }
    New-Item -ItemType Directory -Force G:\nnue-data | Out-Null
    Copy-Item -LiteralPath $book.FullName -Destination G:\nnue-data\8moves_v3.pgn
}
```
All commands above are complete for Sir's specified directories; no placeholders.
Full operation/training details: coach4/datagen/README.md.
