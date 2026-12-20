# Coach 4 Datagen: Muse 36 Fixes Verified

Branch codex/coach4-datagen only. Verified code: 7af1c2d9397e6d9a945e5cf81b9e58fb4b144d3c.
CI 50575752145: SUCCESS on Windows and Linux.
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50575752145
Each platform: 217 default tests / 245 datagen tests, zero failed or ignored;
strict Clippy, formatting, lock, launcher helper checks and lifecycle/PGN replay.
See coach4/results/muse36-20261219/REPORT.md and checks.json.

S1 already fixed at 20959ea: refused new run preserves COMPLETE without INCOMPLETE;
new regression added. S2 sibling-first BEST_NET resolution and startup net hash.
S3 launcher/bench weighting ON at 200 cp, -NoWeight disables; resume inherits policy.
S4 automatic SF discovery refuses multiple candidates; explicit -Stockfish chooses;
Rust prints teacher name/hash before games (launcher already did). S5 requires
COMPLETE and no INCOMPLETE beside EVERY training text input before staging.
N3 spacing fixed and ready commands converted to complete cmd.exe lines.

Sir's worktree G:\coach4-datagen, data G:\nnue-data, BEST_NET
G:\coach4\coach4\pack\BEST_NET.txt. Run wrappers from cmd.exe:
RUN_DATAGEN.cmd, RUN_DATAGEN_BENCH.cmd, RESUME_LATEST.cmd,
COPY_DATAGEN_BOOK.cmd, TRAIN_DATAGEN_LATEST.cmd. Full commands in datagen README.
No real-net PC benchmark or CUDA training was run here.

Resume validates snapshot net/teacher/book and restores policy/counters.
Persistent Zobrist dedupe; one coordinator, checkpointed append and file locks.
Limits stop dispatch and drain in-flight work; output/time can exceed limits.
Benchmark excludes startup/drain and counts only active-window completed work.
SF19 universal official binaries, identity/archive digest/executable hash checked.
Legacy uncheckpointed SF17.1 datasets are NOT migrated.
PGN every ply has post-move White-relative comments; python-chess renders SAN.
Actual archive drives global rounds; DatasetId/GameId avoids crash duplicates.
Durable journal RECOVERS torn uncommitted tails on restart; append is NOT
physically crash-atomic. Keep archive sidecars; do not edit active files.

No merge/tag/release or pushes to ANY coach4/* branch. Next: Sir runs real-net
benchmark and audits throughput/data before scaling. Synthetic CI is not Elo.
