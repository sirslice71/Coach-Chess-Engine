# Coach4 Datagen: Verified Pipeline, Not A Training/Strength Result

Branch codex/coach4-datagen; started from the latest coach4/nnue at task start:
409a123e949b1f12552f4919730d7ff69c12c91e.
Verified code commit: e1cd67b01e5eaf634ee7915a042c5c4298cc52e0.
CI50566534497 SUCCESS on Windows and Linux:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50566534497

## Delivered

Rust coach4-datagen (feature coach4-datagen) uses the net selected by BEST_NET.txt.
Each game: random legal16-ply opening from8moves_v3 +4..8random legal plies,
fixed-node Coach self-play (default5000 visits including quiescence).
18workers default; no36-way search oversubscription.
Per worker: one persistent Stockfish subprocess, Threads1, Hash16,
newgame+clearTT per position, go nodes50000 by default.
Game result and Coach/SF scores are White-relative in the sidecar.
Quiet filters, mate skips, high-cp filtering and bounded heuristic adjudication
are documented in coach4/datagen/README.md. Unresolved caps are NOT labelled draws.
Optional disagreement>=200cp duplicates the target exactly twice, never unbounded.
Unique/weighted counts,game counts,histogram and positions/hour are emitted.
Exact loaded network bytes are kept in net.snapshot.bin with each local dataset.
Failed runs retain INCOMPLETE; trainer adapter rejects them.

Output: Bullet text FEN | SF_cp_white | result_white, plus scores/games TSV.
Reason: available sfbinpack writer is GPL-3.0; no new GPL link in the MIT engine.
The trainer --text path uses pinned MIT bulletformat1.8.0 and streams into
temporary block-shuffled32-byte records (32MB shuffle buffer), then direct loader.
Existing sfbinpack training path is unchanged.

## Checks

On EACH platform:217 full default tests,234 full datagen-build tests,0failed/ignored;
Rust formatting and strict Clippy passed. Seven new datagen tests include:
actual Bullet parser/board/score/result round trip for both colours, sample filters,
hard-node enforcement/recovery, legal self-play, teacher score parsing, invalid input,
and the actual trainer staging/cleanup module (tested without GPU).
Windows launcher PowerShell syntax passed.

Each platform ran exactly2games,2workers,5000Coach nodes and50000teacher nodes.
Teacher was Stockfish17.1. Synthetic repository material net, NOT Sir's trained net.
CI-only draw adjudication (start32,8plies,1999cp band) keeps smoke bounded.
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
machines,2workers and synthetic net: NOT a sustained18worker/i7-12700forecast.
Previous green compatibility run50565818419 measured1451.51Windows/1197.40Linux;
retain that variability, do not present the faster result as an optimization.
No production dataset generation, CUDA training, GPU validation or Elo test was run.
The text adapter itself is exercised through actual Bullet types; the full CUDA
trainer build/run remains on Sir's PC (existing CUDA setup).

## Run On Sir's PC

Do not switch the worktree another session uses. Create a separate worktree once:
```powershell
git -C G:\coach4 fetch origin codex/coach4-datagen
git -C G:\coach4 worktree add G:\coach4-datagen origin/codex/coach4-datagen
powershell -NoProfile -ExecutionPolicy Bypass -File G:\coach4-datagen\coach4\pack\run_datagen.ps1 -Repo G:\coach4-datagen -BestNet G:\coach4\coach4\pack\BEST_NET.txt -Data G:\nnue-data
```
The launcher builds the binary and finds actual Stockfish/book paths using
Get-ChildItem; it fails clearly if either is missing. No placeholders.
Add -WeightDisagreement -DisagreementCp 200 to enable duplication.
Full direct CLI, discovery and training commands: coach4/datagen/README.md.

Only codex/coach4-datagen was pushed. No merge,tag,release or changes to
coach4/nnue,coach4/search-tune,coach4/clock-lead. Shared search edits are solely
the datagen-feature-gated node budget. Report/checks commits after the verified
source contain evidence only, not engine/trainer changes.
