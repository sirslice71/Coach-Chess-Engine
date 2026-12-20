# Coach4 self-play data generator

Branch codex/coach4-datagen, based on coach4/nnue at
409a123e949b1f12552f4919730d7ff69c12c91e. No pushes to the other working branches.
CPU-only generation/relabel; RTX3080 is for subsequent CUDA training.

## Ready to run on Sir's PC

Keep the active G:\coach4 worktree intact. Create a separate worktree once:

```powershell
git -C G:\coach4 fetch origin codex/coach4-datagen
git -C G:\coach4 worktree add G:\coach4-datagen origin/codex/coach4-datagen
powershell -NoProfile -ExecutionPolicy Bypass -File G:\coach4-datagen\coach4\pack\run_datagen.ps1 -Repo G:\coach4-datagen -BestNet G:\coach4\coach4\pack\BEST_NET.txt -Data G:\nnue-data
```

The launcher builds the Rust binary, uses BEST_NET.txt (absolute net path, or
path relative to that file/source repo/trainer), and resolves actual Stockfish
and 8moves_v3.pgn paths using Get-ChildItem under G:\nnue-data, Downloads and
the pack folder. Missing files fail with a message; no guessed net or engine
substitution. It selects the most recently modified matching Stockfish EXE;
check the reported identity before trusting a production run.

Defaults:18workers,1000games,Coach5000nodes per move,Stockfish50000nodes per
kept position,1Stockfish search thread per worker,Hash16MB per engine.
Each worker alternates self-play and relabel work, not36 simultaneous searches.
Output goes to a NEW G:\nnue-data\selfplay\run-TIMESTAMP directory. No overwrites/resume
of a partly written dataset. Use fewer workers if any engine matches are running.

Explicit discovery and direct binary invocation (after the launcher build):

```powershell
Set-Location G:\coach4-datagen
$roots = @('G:\nnue-data', "$env:USERPROFILE\Downloads", 'G:\coach4\coach4\pack')
$sf = $roots | Where-Object { Test-Path -LiteralPath $_ } | ForEach-Object { Get-ChildItem -LiteralPath $_ -Filter '*stockfish*.exe' -File -Recurse -ErrorAction SilentlyContinue } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
$book = $roots | Where-Object { Test-Path -LiteralPath $_ } | ForEach-Object { Get-ChildItem -LiteralPath $_ -Filter '8moves_v3.pgn' -File -Recurse -ErrorAction SilentlyContinue } | Select-Object -First 1
if (-not $sf -or -not $book) { throw 'Stockfish or 8moves_v3.pgn not found' }
$out = Join-Path 'G:\nnue-data\selfplay' ('run-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
& G:\coach4-datagen\coach3\target\release\coach4-datagen.exe --best-net G:\coach4\coach4\pack\BEST_NET.txt --book $book.FullName --stockfish $sf.FullName --out $out --threads 18 --games 1000 --nodes 5000 --sf-nodes 50000 --hash 16 --seed 20261219 --weight-disagreement --disagreement-cp 200
if ($LASTEXITCODE -ne 0) { throw 'Datagen incomplete; inspect output before training' }
```

To run without PGN parsing/Python at runtime, prepare a UCI book once:
```powershell
Set-Location G:\coach4-datagen
python -m pip install --disable-pip-version-check --no-deps chess==1.11.2
$book = Get-ChildItem -LiteralPath G:\nnue-data,"$env:USERPROFILE\Downloads" -Filter 8moves_v3.pgn -File -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $book) { throw '8moves_v3.pgn not found' }
python coach4\datagen\prepare_book.py $book.FullName | Set-Content -Encoding ascii G:\nnue-data\8moves_v3.uci
```
Use --book G:\nnue-data\8moves_v3.uci for direct binary calls.
python-chess is an external PGN parser, not linked/copied into the MIT engine.

## Sampling and labels

Random16-ply book line +4..8 uniformly chosen legal plies, seeded per game.
Self-play uses the loaded net for both colours and a datagen-only hard node
budget counting interior plus quiescence visits. Normal UCI/default search
behavior is unchanged. Fewer visits are possible for terminal/depth-exhausted
searches; no visits exceed the budget.
Positions in check, immediately after a capture/promotion, with a tactical or
castling next move, with no completed search depth, or mate-class Coach scores
are not emitted. Stockfish mates and labels beyond10000cp are skipped.
Every chosen move and book line is checked legally.

Stockfish is a persistent subprocess per worker, Threads1, clear TT/newgame
before each independent go nodes50000. Record both scores White-relative.
Teacher faults/timeouts abort the run, retain INCOMPLETE and reap children.
No failed search is silently turned into a draw/zero label.

Actual mate/stalemate/rule draws take precedence. Default heuristic adjudication
starts after80plies: >=1500cp for8 consecutive plies with the same winning colour,
or |score|<=10cp for24 consecutive plies. Scores are Coach search scores.
512-ply unresolved games are logged with result* and ALL their samples dropped:
a game-length cap is not assumed to be a genuine draw.
Heuristic results are not tablebase proofs. Audit a sample before expensive training.

## Output and Bullet training

- positions-NN.txt: exactly FEN | stockfish_cp_white | result_white.
- scores-NN.tsv: FEN,move,ply,Coach/SF scores,result,weight and actual node counts.
- games-NN.tsv: full legal UCI game,opening index,random plies,result and end reason.
- CONFIG.txt, teacher-NN.txt, net.snapshot.bin: settings,teacher identity and exact
  loaded net bytes (preserved locally, not committed).
- stats.json: unique kept positions,games,resolved/unresolved,weighted rows,
  disagreement bins[0..49,50..99,100..199,200..399,>=400]cp and positions/hour.
- COMPLETE only on success; INCOMPLETE stays after failure. Periodic stats every30s.

With --weight-disagreement, |Coach-SF|>=--disagreement-cp (default200) gives2
identical training rows, otherwise1. Sidecar stores one unique record withweight.
This changes sampling, not score targets. Split train/validation by GAME before
duplication; never treat duplicates as independent validation evidence.

sfbinpack's available writer is GPL-3.0; we do not link it into the MIT engine.
Bullet text is documented by https://github.com/jw1912/bulletformat (MIT).
Existing trainer binpack behavior stays unchanged. New --text path parses using
the same pinned bulletformat1.8.0 as Bullet, streams to temporary32-byte records
with a32MB bounded block shuffle, then uses Bullet's direct loader.
No entire text corpus is loaded into RAM. Temporary binary disk space is32bytes
per weighted row; staging is cleaned after training, but inspect stale .bullet-stage
directories after a forcible process kill. Shuffle is per block/per shard, not a
uniform global shuffle across arbitrarily large files; data mixing remains important.

Train the latest completed run with the CUDA trainer (ready-to-run discovery):

```powershell
Set-Location G:\coach4-datagen\coach4\trainer
cargo build --release --locked --features cuda
if ($LASTEXITCODE -ne 0) { throw 'CUDA trainer build failed' }
$run = Get-ChildItem -LiteralPath G:\nnue-data\selfplay -Directory | Where-Object { (Test-Path -LiteralPath (Join-Path $_.FullName 'COMPLETE')) -and -not (Test-Path -LiteralPath (Join-Path $_.FullName 'INCOMPLETE')) } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $run) { throw 'No completed datagen run found' }
$files = Get-ChildItem -LiteralPath $run.FullName -Filter 'positions-*.txt' -File | Where-Object Length -gt 0
if (-not $files) { throw 'No kept positions' }
$data = ($files.FullName -join '+')
& .\target\release\coach4-trainer.exe train $data --text --id coach4-selfplay --superbatches 40 --threads 6 --out G:\nnue-data\checkpoints --hidden 512 --qb 128 --l1-clip 0.99
```

A1000-game dataset is a pipeline start, not enough diverse data to justify40
superbatches alone. Mix with the established corpus and hold out independent games.
The command shows mechanics, not an accepted training schedule/strength claim.

## Verification

Rust unit tests use Bullet's actual parser on White/Black positions, checking
score/result orientation, board round-trip, quiet filtering, hard-node limits and
legal self-play replay. They exercise the actual trainer text adapter without GPU.
CI runs full default+datagen tests and strict Clippy, plus exactly2self-play games,
Stockfish relabel at50000nodes and independent python-chess replay/row audit.
CI uses a synthetic material net and deliberately short draw adjudication; it is
not training-quality data or a Windows throughput forecast. See the result report
for measured positions/hour and CI IDs. No model training or long matches in CI.
