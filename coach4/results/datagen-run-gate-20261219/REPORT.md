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
CI verification pending.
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
