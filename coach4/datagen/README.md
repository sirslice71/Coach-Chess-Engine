# Coach 4 Datagen: SF19, Timed Runs, Resume And PGN

Only branch codex/coach4-datagen. No merge/tag/release. Engine tuning/defaults unchanged.
Outputs and the shared PGN live on G:\nnue-data, not in the worktree.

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

## Stockfish 19 Only

If G:\nnue-data\stockfish-19 has no Stockfish EXE, the launcher downloads from:
https://github.com/official-stockfish/Stockfish/releases/tag/sf_19
and verifies the archive against the release asset's SHA-256 digest.

SF19 changed to universal binaries; there is NO separate AVX2 ZIP in this release.
The official stockfish-windows-x86-64-universal.zip selects the best available
CPU implementation automatically (including AVX2). The launcher says so explicitly.
It prints the executable SHA-256 and checks the UCI id name before generation.
The Rust binary independently rejects any teacher not identifying Stockfish 19.
metadata.json and the final pasteable block include actual name and executable
SHA-256. Resume rejects a changed teacher binary as well as a changed net.
CI uses the official SF19 universal binaries on both Windows and Linux.

Automatic teacher discovery refuses multiple matching executables; pass -Stockfish explicitly to choose one. Net SHA-256, teacher id name and executable SHA-256 are printed before games by the Rust binary as well as recorded in metadata.
BEST_NET entries resolve beside BEST_NET.txt before any working-directory fallback.

## Stop And Benchmark Semantics

- --minutes N / -Minutes N and --max-positions N / -MaxPositions N stop dispatching
  new games. Active games, Stockfish relabelling and PGN work finish and flush.
- Ctrl+C (or Windows Ctrl+Break) takes the same drain path; COMPLETE is written.
- Limits are dispatch thresholds. Finishing the remaining games may overshoot
  the position cap and extend wall time past the requested minutes.
- Fatal engine/protocol/I/O errors remain INCOMPLETE, not falsely COMPLETE.
- -Bench 5 / --bench 5 uses a 5-minute ACTIVE
  window after book/net/teacher/formatter warmup. Startup is excluded.
- Benchmark positions/hour and games/hour count fully committed games within
  that active window. Drain is reported separately, not credited to the 5 minutes.
- Average Coach ms is per searched position (including separate PGN diagnostics);
  average Stockfish ms is per label/annotation search. Not per duplicated row.
- CPU is sampled datagen plus child-process CPU, normalized to logical CPUs.
  Tiny windows can have no CPU sample (null). This is a sampled estimate.
- Final block also gives cumulative dataset positions, games, generation hours,
  positions/hour, histogram, output path, net SHA-256, SF name/SHA and PGN last Round.

## Resume, Dedupe And Crash Recovery

Schema 2 datasets have metadata.json, checkpoint.json, book.snapshot.uci, net.snapshot.bin,
positions-00.txt, scores-00.tsv, games-00.tsv and zobrist.bin.
One coordinator appends output; OS file locks reject concurrent writers.
Checkpointed file lengths are authoritative: on resume an uncommitted crash tail
is truncated; committed rows/counts remain. A truncated committed file is an error.
Net bytes and snapshot SHA-256 must match metadata; teacher name/SHA and book
are also verified. Completed or checkpointed INCOMPLETE runs can resume.
Older uncheckpointed SF17.1 datasets are NOT migrated or mixed into SF19 data:
keep them unchanged and start a new dataset.

The dataset's full-position Zobrist keys form a shared in-memory set, rebuilt
from zobrist.bin on resume. Repeated keys are skipped; dedupe_skipped is reported.
Memory grows with unique keys. Deliberate disagreement weight 2 copies are NOT
unique positions; they remain two training rows but one sidecar/key record.
Train/validation splits must group by dataset+game BEFORE duplication.

## Shared Annotated PGN

run_datagen.ps1 defaults to G:\nnue-data\selfplay\coach-selfplay.pgn
(or Data\selfplay\coach-selfplay.pgn when Data changes).
Binary option: --pgn FILE. PGN logging is optional in the binary, on in the launcher.
Every completed game is appended, including unresolved ply caps (Result*, not fake draws).
Headers: Event Coach selfplay, Date, global Round, White/Black Coach 4.0, NetSHA256,
Stockfish, StockfishSHA256, Nodes, SFNodes, Result, Termination, DatasetId, GameId.
Round continues from the ACTUAL PGN across new datasets and resumes.
Each ply has post-move White-relative {sf=+0.35 coach=+0.20} style annotations;
mate values use #N (negative for Black's advantage; #-0 for an already mated White).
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

Random 16-ply 8moves_v3 opening +4..8 legal random plies.
Default Coach 5000 nodes (interior+quiescence), Stockfish 50000 nodes, Hash 16, Threads 1
per teacher. Quiet-position filters exclude checks, previous/current captures and
promotions, castling and mate scores. Teacher labels beyond 10000 cp are filtered.
Heuristic result adjudication starts at 80 plies: 1500 cp same winner 8 plies, or
|score|<=10 cp for 24 plies. Unresolved 512-ply games have no training samples.
These are heuristics, not tablebase proofs.

Bullet text FEN | SF_cp_white | result_white; TSV keeps Coach/SF scores and result.
The GPL sfbinpack writer is not linked into the MIT engine; pinned MIT Bullet
format 1.8.0 parses the text. Existing trainer binpack path stays unchanged.
The --text adapter streams into temporary 32-byte records with a bounded 32 MB
per-block shuffle, then the direct Bullet loader. It is not a global uniform
shuffle over arbitrary-sized corpora. Staging is removed on normal exit; inspect
stale .bullet-stage directories after a forcible kill.

Train the latest COMPLETE dataset (existing CUDA setup required):
```cmd
cd /d G:\coach4-datagen && coach4\pack\TRAIN_DATAGEN_LATEST.cmd
```
Every text input must have COMPLETE beside it and must not have INCOMPLETE.
The trainer preflights ALL input folders before creating staging files.
Small batches establish pipeline correctness, not a sufficient training corpus.
Mix/audit/hold out independent games before spending GPU time.

## Tests

Full default and datagen tests, strict Clippy, Windows/Linux matrix.
CI covers timed/position stops, real SIGINT/Windows Ctrl+Break draining, append/resume,
changed net/teacher rejection, exclusive locks, torn-tail recovery, persistent dedupe,
benchmark metrics, PGN two-run append/global rounds/all-ply comments via python-chess.
Synthetic nets and short CI-only adjudication are not a production benchmark.
No 5-minute real-net PC benchmark or CUDA training is run by the agent.

## Saved Summary And Run Gate

Every owned run writes RUN-SUMMARY.txt in its dataset folder, with the SAME final
pasteable block printed to the console. Success, timed stops and Ctrl+C say
COMPLETE; handled fatal errors say INCOMPLETE with committed checkpoint counts.
Preflight failures before acquiring/validating a dataset do not modify that
folder or overwrite a good prior summary. Abrupt kill/power loss cannot execute
cleanup; resume is required to recover and produce a new final summary.
Disk failures may prevent writing the summary and are reported on stderr.
A resumed session replaces the summary with its latest cumulative results.

Progress is printed every 60 seconds during active work AND drain, even when no
game has finished. Positions/hour uses unique positions committed THIS session.
ETA is to the earliest requested minute/position dispatch threshold; finishing
in-flight games takes extra time. Position ETA is unknown before the first
completed positions. With no time/position limit there is no ETA.

Validate the latest checkpointed run (returns nonzero if still INCOMPLETE):
```cmd
cd /d G:\coach4-datagen && coach4\pack\CHECK_DATAGEN_RUN.cmd -Latest
```

CHECK_DATAGEN_RUN.cmd also accepts a specific run folder as its first, quoted
argument. -Data changes the default G:\nnue-data root; -Stockfish selects an
explicit teacher executable if older runs need help locating it.
The checker prints PASS or the first FAIL and exits 0 or nonzero respectively.
It never repairs or writes data. It requires python-chess (installed by generation).

Checks: COMPLETE and no INCOMPLETE; stats/checkpoint counts and byte lengths;
net snapshot and actual teacher executable hashes against metadata/stats; worker
teacher identities; every training line's valid FEN, score/result and weighted
sidecar match; histogram; games.tsv count; and each dataset game in the shared
PGN, with matching moves/result/net/teacher headers. An absent PGN fails rather
than claiming a successful archive check. Old runs without stockfish_path use
the unique executable in the data root's stockfish-19 cache, or -Stockfish.
An active/restarted dataset or changing checkpoint is refused.

## Dashboard Stop And Active Run

At DATAGEN_READY, the generator publishes the absolute run folder in
G:\nnue-data\selfplay\ACTIVE_RUN.txt (beside the run directories). An OS lock
prevents two runs claiming the same dashboard pointer. Stale pointers from an
abrupt prior crash are replaced once that lock is acquired. COMPLETE or handled
INCOMPLETE exit removes the pointer; abrupt kill/power loss cannot run cleanup.

Create STOP inside the active folder to stop NEW game dispatch, drain current
games/labels/PGN exactly like Ctrl+C, write COMPLETE, remove STOP, and finish with
Stop reason: stop-file. The file is checked on coordinator polls and before
dispatch. It is removed only after a durable graceful finish; failed runs keep it.

Stop the current run from any Command Prompt:
```cmd
cd /d G:\coach4-datagen && for /f "usebackq delims=" %R in ("G:\nnue-data\selfplay\ACTIVE_RUN.txt") do type nul > "%R\STOP"
```
This interactive cmd.exe command uses %R; a batch-file controller uses %%R.
Keep RUN-SUMMARY.txt after the console closes; it is replaced by the next resumed
session's summary. The current running older binary does not gain these features
until it exits and you update/relaunch.

## Muse 37 Reliability Follow-Up

The shared PGN is locked before creating or reopening the dataset, so a refused
second writer leaves no new INCOMPLETE run. New-run emptiness is checked before
creating .datagen.lock and rechecked under the lock. Resume validates all four
committed file lengths before truncating any crash tail.
Worker-local seen keys prevent repeated training samples being relabelled.
PGN diagnostics still annotate every ply independently of training selection.

ctrlc's termination feature is enabled: SIGTERM and SIGHUP use the same graceful
drain as Ctrl+C (the existing stop_reason remains ctrl-c for these signals).
Windows console-close handling is subject to the operating system's short
timeout: do NOT assume a long game/label/PGN drain can finish after closing the
window. Use STOP or Ctrl+C and wait for COMPLETE before closing it.
Microsoft documents a usual five-second CTRL_CLOSE_EVENT limit:
https://learn.microsoft.com/en-us/windows/console/handlerroutine
CI tests real SIGTERM/SIGHUP on Linux and Ctrl+Break on Windows, not manual
console-window closing. Forced termination/power loss still needs resume.

S2 and S5 were already introduced at 7af1c2d: BEST_NET resolves beside its file
first and startup prints the net SHA; every text-training input requires
COMPLETE beside it and no INCOMPLETE. Status text COMPLETE/INCOMPLETE was already
fixed at 421c87c, and "exactly 16" spacing at 7af1c2d.
Bad-net errors now identify both selected and snapshot paths where applicable.

Only after the current generation exits, update from any Command Prompt:
```cmd
cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen
```

Start a new 30-minute run:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30
```

Check the latest checkpointed run:
```cmd
cd /d G:\coach4-datagen && coach4\pack\CHECK_DATAGEN_RUN.cmd -Latest
```

Resume the latest dataset for another 30 minutes:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RESUME_LATEST.cmd -Minutes 30
```

## Muse 38 Follow-Up

RESUME_LATEST skips checkpoints with zero finished games (including old N-S6
skeletons), malformed/missing counts, or negative positions. Before launching it
prints the chosen folder plus finished-game and unique-position counts.
Explicit -Resume remains available for deliberately recovering a zero-game run.
A refused completed resume reports that it was refused and remains unchanged,
only when metadata/checkpoint/stats fingerprints and COMPLETE markers confirm
that claim; genuine incomplete errors keep the INCOMPLETE diagnostic.
A --no-weight policy mismatch now names --no-weight, not its normalized key.
