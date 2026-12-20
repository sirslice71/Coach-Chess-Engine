# Datagen Run Summary, Validator And Progress

Base: 580abfd80dc1369036c58e124655578a59a42685; branch codex/coach4-datagen only.
No engine search/evaluation changes; no merge, tag, release or coach4/* pushes.

Delivered: persisted identical final summary, read-only streaming integrity gate,
and 60-second progress/ETA reporting independent of game completion events.
Handled failures after dataset ownership preserve INCOMPLETE summaries; refused
preflight reruns never overwrite a valid completed dataset. No claim that an
abrupt process kill or failed disk write can execute cleanup.

Tests include summary format, ETA math, zero-position ETA, timed/Ctrl+C saved
summaries, owned-run startup failure, actual generated dataset/PGN validation,
and corrupted marker/count/net/teacher/line/PGN refusal plus CLI exit codes.
Verified code: 421c87ccd3482a9a8aeefc48cb28f50a87ea3721.
CI 50578910603: SUCCESS on Windows and Linux.
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50578910603

Each platform: 217 full default tests / 249 full datagen tests, zero failed or
ignored; strict all-target Clippy, formatting, lock and launcher checks passed.
Actual SF19 self-play, saved summary/console equality, COMPLETE/INCOMPLETE summaries,
STOP-file drain/removal, ACTIVE_RUN publication/cleanup, resume and legal PGN replay
passed. Read-only validator passed on actual generated datasets; eight synthetic
positive/corruption cases checked CLI exit codes and no writes. ETA unit tests
cover both limits, zero throughput and draining. No real-net PC benchmark or
CUDA training was run; Sir's ongoing generation was not accessed.
The final evidence commit changes documentation only.
Sir's running generation was NOT touched; no local searches/builds were started.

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
