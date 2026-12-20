# Coach4 Datagen Handoff: Ready For Sir To Run

Branch codex/coach4-datagen only. Base409a123; verified codee1cd67b.
CI50566534497 green (Windows+Linux,217default/234datagen tests each,Clippy,format,
2-game smoke each with5000Coach/50000SF nodes,actual Bullet parser/adapter,
BEST_NET BOM/quoted-path handling,legal replay,0orphan Stockfish).
See coach4/results/datagen-20261219/REPORT.md and checks.json.

Run in separate G:\coach4-datagen worktree; use original
G:\coach4\coach4\pack\BEST_NET.txt, output G:\nnue-data.
Launcher coach4/pack/RUN_DATAGEN.cmd / run_datagen.ps1; default18workers/1000games.
No generation or GPU training started on Sir's PC.
Bullet text + TSV sidecars; trainer --text does bounded32MB block-shuffle conversion.
Do not claim training quality, sustained throughput or Elo from the synthetic smoke.
Latest PPH699.90Windows/1214.48Linux includes startup,6unique positions per platform.
Full CUDA trainer is not exercised in hosted CI; exact adapter module is tested.

No push/merge to coach4/nnue,coach4/search-tune,coach4/clock-lead; no tags/releases.
Node budget is datagen-feature-only; normal engine defaults are unchanged.
Next action belongs to Sir: run a small real-net batch, audit labels/game results
and throughput, then decide production scale/mixing/independent validation.
