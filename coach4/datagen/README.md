# Coach4 Datagen: SF19, Timed Runs, Resume And PGN

Only branch codex/coach4-datagen. No merge/tag/release. Engine tuning/defaults unchanged.
Outputs and the shared PGN live on G:\nnue-data, not in the worktree.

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

## Stockfish19 Only

If G:\nnue-data\stockfish-19 has no Stockfish EXE, the launcher downloads from:
https://github.com/official-stockfish/Stockfish/releases/tag/sf_19
and verifies the archive against the release asset's SHA-256 digest.

SF19 changed to universal binaries; there is NO separate AVX2 ZIP in this release.
The official stockfish-windows-x86-64-universal.zip selects the best available
CPU implementation automatically (including AVX2). The launcher says so explicitly.
It prints the executable SHA-256 and checks the UCI id name before generation.
The Rust binary independently rejects any teacher not identifying Stockfish19.
metadata.json and the final pasteable block include actual name and executable
SHA-256. Resume rejects a changed teacher binary as well as a changed net.
CI uses the official SF19 universal binaries on both Windows and Linux.

Optional explicit discovery (not needed for the default cache):
```powershell
Get-ChildItem -LiteralPath G:\nnue-data\stockfish-19 -Filter '*stockfish*.exe' -File -Recurse | Select-Object FullName
Get-ChildItem -LiteralPath G:\nnue-data,"$env:USERPROFILE\Downloads" -Filter 8moves_v3.pgn -File -Recurse -ErrorAction SilentlyContinue | Select-Object FullName
```

## Stop And Benchmark Semantics

- --minutes N / -Minutes N and --max-positions N / -MaxPositions N stop dispatching
  new games. Active games,Stockfish relabelling and PGN work finish and flush.
- Ctrl+C (or Windows Ctrl+Break) takes the same drain path; COMPLETE is written.
- Limits are dispatch thresholds. Finishing the remaining games may overshoot
  the position cap and extend wall time past the requested minutes.
- Fatal engine/protocol/I/O errors remain INCOMPLETE, not falsely COMPLETE.
- -Bench 5 / --bench 5 uses a5minute ACTIVE
  window after book/net/teacher/formatter warmup. Startup is excluded.
- Benchmark positions/hour and games/hour count fully committed games within
  that active window. Drain is reported separately, not credited to the5minutes.
- Average Coach ms is per searched position (including separate PGN diagnostics);
  average Stockfish ms is per label/annotation search. Not per duplicated row.
- CPU is sampled datagen plus child-process CPU, normalized to logical CPUs.
  Tiny windows can have no CPU sample (null). This is a sampled estimate.
- Final block also gives cumulative dataset positions,games,generation hours,
  positions/hour,histogram,output path,net SHA-256,SF name/SHA and PGN last Round.

## Resume, Dedupe And Crash Recovery

Schema2 datasets have metadata.json,checkpoint.json,book.snapshot.uci,net.snapshot.bin,
positions-00.txt,scores-00.tsv,games-00.tsv and zobrist.bin.
One coordinator appends output; OS file locks reject concurrent writers.
Checkpointed file lengths are authoritative: on resume an uncommitted crash tail
is truncated; committed rows/counts remain. A truncated committed file is an error.
Net bytes and snapshot SHA-256 must match metadata; teacher name/SHA and book
are also verified. Completed or checkpointed INCOMPLETE runs can resume.
Older uncheckpointed SF17.1 datasets are NOT migrated or mixed into SF19 data:
keep them unchanged and start a new dataset.

The dataset's full-position Zobrist keys form a shared in-memory set, rebuilt
from zobrist.bin on resume. Repeated keys are skipped; dedupe_skipped is reported.
Memory grows with unique keys. Deliberate disagreement weight2 copies are NOT
unique positions; they remain two training rows but one sidecar/key record.
Train/validation splits must group by dataset+game BEFORE duplication.

## Shared Annotated PGN

run_datagen.ps1 defaults to G:\nnue-data\selfplay\coach-selfplay.pgn
(or Data\selfplay\coach-selfplay.pgn when Data changes).
Binary option: --pgn FILE. PGN logging is optional in the binary, on in the launcher.
Every completed game is appended, including unresolved ply caps (Result*, not fake draws).
Headers: Event Coach selfplay,Date,global Round,White/Black Coach4.0,NetSHA256,
Stockfish,StockfishSHA256,Nodes,SFNodes,Result,Termination,DatasetId,GameId.
Round continues from the ACTUAL PGN across new datasets and resumes.
Each ply has post-move White-relative {sf=+0.35 coach=+0.20} style annotations;
mate values use#N (negative for Black's advantage;#-0 for an already mated White).
Played-search scores are reused where available; book/random/final positions get
separate Coach analysis. Missing SF evaluations are scored independently at
the teacher budget, including positions excluded from training. Exact terminal
mate/stalemate values require no additional teacher search.
This extra analysis is included in benchmark cost and cannot change played moves.

python-chess generates SAN and validates the whole game before the append.
One complete game buffer is appended, with a durable pending journal and separate
file lock. On restart, a torn UNCOMMITTED tail matching that journal is recovered;
committed prior games are never rewritten. DatasetId+GameId prevents duplicate
archive entries after a crash/replay. A corrupt/unowned PGN tail is refused.
Plain filesystem append is NOT physically crash-atomic: a sudden power/process
failure can leave a torn tail UNTIL recovery; we do not claim otherwise.
External readers should reopen after recovery; do not edit an active archive.
.state.json/.pending.json/.lock sidecars belong to this archive.

## Sampling And Training

Random16-ply8moves_v3 opening +4..8legal random plies.
Default Coach5000nodes (interior+quiescence),Stockfish50000nodes,Hash16,Threads1
per teacher. Quiet-position filters exclude checks,previous/current captures and
promotions,castling and mate scores. Teacher labels beyond10000cp are filtered.
Heuristic result adjudication starts at80plies:1500cp same winner8plies,or
|score|<=10cp24plies. Unresolved512ply games have no training samples.
These are heuristics,not tablebase proofs.

Bullet text FEN | SF_cp_white | result_white; TSV keeps Coach/SF scores and result.
The GPL sfbinpack writer is not linked into the MIT engine; pinned MIT Bullet
format1.8.0 parses the text. Existing trainer binpack path stays unchanged.
The --text adapter streams into temporary32-byte records with a bounded32MB
per-block shuffle, then the direct Bullet loader. It is not a global uniform
shuffle over arbitrary-sized corpora. Staging is removed on normal exit; inspect
stale .bullet-stage directories after a forcible kill.

Train the latest COMPLETE dataset (existing CUDA setup required):
```powershell
Set-Location G:\coach4-datagen\coach4\trainer
cargo build --release --locked --features cuda
if ($LASTEXITCODE -ne 0) { throw 'CUDA trainer build failed' }
$run = Get-ChildItem -LiteralPath G:\nnue-data\selfplay -Directory | Where-Object { (Test-Path -LiteralPath (Join-Path $_.FullName 'COMPLETE')) -and -not (Test-Path -LiteralPath (Join-Path $_.FullName 'INCOMPLETE')) } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $run) { throw 'No completed dataset' }
$files = Get-ChildItem -LiteralPath $run.FullName -Filter 'positions-*.txt' -File | Where-Object Length -gt 0
if (-not $files) { throw 'No training positions' }
& .\target\release\coach4-trainer.exe train ($files.FullName -join '+') --text --id coach4-selfplay --superbatches 40 --threads 6 --out G:\nnue-data\checkpoints --hidden 512 --qb 128 --l1-clip 0.99
```
Small batches establish pipeline correctness,not a sufficient training corpus.
Mix/audit/hold out independent games before spending GPU time.

## Tests

Full default and datagen tests,strict Clippy,Windows/Linux matrix.
CI covers timed/position stops,real SIGINT/Windows Ctrl+Break draining,append/resume,
changed net/teacher rejection,exclusive locks,torn-tail recovery,persistent dedupe,
benchmark metrics,PGN two-run append/global rounds/all-ply comments via python-chess.
Synthetic nets and short CI-only adjudication are not a production benchmark.
No5minute real-net PC benchmark or CUDA training is run by the agent.
