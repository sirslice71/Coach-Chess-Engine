# Coach 4 Datagen: Lifecycle + SF19 + PGN Ready

Branch codex/coach4-datagen only; verified code 20959ea.
CI 50572366057 SUCCESS Windows/Linux:217 default/241 datagen tests each,
strict Clippy, format, lock, legal replay, actual SIGINT/Ctrl+Break drains,
resume/hash refusal, dedupe, crash recovery,11 parseable PGN games per platform.
See coach4/results/datagen-lifecycle-20261219/REPORT.md and checks.json.

Sir PC: G:\coach4-datagen, dataG:\nnue-data, real BEST_NET:
G:\coach4\coach4\pack\BEST_NET.txt.
RUN_DATAGEN_BENCH.cmd defaults5minutes/18 workers; launcher -Minutes/-MaxPositions/
- Resume/-Pgn. Default shared PGN G:\nnue-data\selfplay\coach-selfplay.pgn.
SF19 official universal binary (no standalone AVX2 ZIP), auto-cached, identity/hash
verified before games and recorded in metadata/final summary/PGN headers.
No real-net five-minute PC benchmark or CUDA training has run here.

Store single-writer transactional append/checkpoint with OS lock and Zobrist index.
Resume inherits label policy; rejects changed net/teacher/book. Legacy uncheckpointed
SF17.1 datasets are NOT migrated. Caps stop dispatch; in-flight work can overshoot.
Bench excludes startup/drain; only active-window committed work earns throughput.
PGN every move annotated post-move White-relative; separate diagnostics never affect
played moves. PGN archive counter scans actual file, ID keys prevent crash duplicates.
Complete game buffer +durable journal recovers a torn tail on restart; NOT a claim
of physically atomic filesystem writes. Python-chess handles SAN, not hand-written code.

No merge/tag/release/push to coach4/nnue, coach4/search-tune, coach4/clock-lead,
coach4/dashboard. Next action: Sir runs real BEST_NET benchmark; inspect data quality
and memory/throughput before scaling. Do not infer Elo from synthetic CI smokes.

## Muse 36 Follow-Up

S1 was already fixed at 20959ea; new regression covers refused completed-folder rerun.
S2 sibling-first BEST_NET resolution and startup SHA; S3 default weighting at 200 cp
with -NoWeight and resume inheritance; S4 ambiguous automatic teacher refusal plus
Rust startup identity/SHA; S5 preflight COMPLETE and no INCOMPLETE for every input.
CMD helpers: RESUME_LATEST.cmd, COPY_DATAGEN_BOOK.cmd, TRAIN_DATAGEN_LATEST.cmd.
See coach4/datagen/README.md for full cmd.exe commands and the Muse 36 report
for the final code commit and Windows/Linux CI evidence.
