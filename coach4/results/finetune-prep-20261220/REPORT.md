# Fine-Tune Preparation

Bottom line: HOLD TRAINING. No training or net matches started. New
approval-gated launchers are prepared for Sir's 2-3-night collection plan.
Only codex/coach4-datagen changed; engine search/eval/defaults untouched.

## Calibration

Same frozen audit CSV, 2000 total, one SF mate excluded, 1587 fit and 412
whole-chunk holdout. V2 fits bin means of sigmoid(Leela cp/400), PAVA in
probability space, 400*logit, odd symmetry; neither map auto-selected.

| Held-out metric (pp RMS) | V1 | V2 |
| --- | ---: | ---: |
| Requested sigmoid400 expected-score space | 3.711413655 | 3.405580739 |
| Native Leela producer Q continuity | 4.173469232 | 4.090064503 |

V2 LF SHA-256: 58417de3a16d24badcace70df0e2fcca7150fff74ef34cf1097cafee8751b70a.
The CSV acquired an identical raw_stockfish_cp_white alias after the original
audit SHA was calculated. The fitter proves removing ONLY that alias
reconstructs the original SHA; provenance records both identities.
No additional CSV/FEN data is published, and no SF calls were made.

## Implementation And Caveats

Checkpoint initialization imports four named weight tensors only; fresh
Adam moments and new cosine schedule. Width/QB/clip are verified. CPU
gate compares every float bit and forward evaluations; no optimizer steps.
Unknown legacy checkpoint clip is refused; exact target profile is hash-pinned.
Target source profile: H 1536, QB 128, clip0.99, weights SHA
f4519116623015dc840a7f06a2f4d1aa02b1b8c0e4a7c98627a4a27fbc05565b.

Raw400 filter drops mates and abs(raw)>400 while preserving source bytes;
kept/dropped/filter metadata and Zobrist alignment are tested. Repeated/+
selfplay sources are pooled by rows with per-file SHA/count manifests.
Passes = share*SB*100007936/rows; at 3% SB 8 one million rows means24.001905.
Leela upstream entropy and parallel conversion prevent identical seeded
data order. Both fine-tunes use 256 MB buffers, same start weights and seed,
but this limitation is explicit rather than a false paired-order claim.

Both launchers require approval and wait for idle. Presets: test3%,control0%,
SB 8, LR 0.0001 cosine to 0.000000243, WDL 0.3 H 1536 QB 128 clip 0.99 threads 6,
seed 20261220. Match cap 2000 pairs each,8+.1,existingSPRT,Hash 16,NoPromote.
Opponent snapshot is common to both. Approximate delta error assumes
independence and does not model shared-opening covariance or SPRT stopping.

Full ready-to-run cmd.exe lines, no placeholders: ../../datagen/README.md.
No production relabel was run. Original dataset and earlier unfiltered V1
copy remain untouched. Training remains on HOLD.

## Verification Evidence

Full code at be970767d36b4cc28b0c183fd7704880e29c066f:
[Windows and Linux CI, both green](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50710642452).
217 default and 266 datagen Rust tests per platform; strict Clippy; seven
trainer CPU tests (weights/evaluation, width/QB/clip rejection, pooled file
hashes/counts and parser guards); Leela fixture/teacher audit; native Windows
PowerShell 5.1 and PowerShell 7 launcher approval/idle/history checks.
Python selector tests2, V2 tests2, scale-statistics tests8.

The closing validation commit adds an eighth relabel test: the actual offline
rewriter must keep exactly {-400,0,400}, drop {-401,+401,mate}, retain the
matching Zobrist keys, record 3 kept/3 dropped/1 mate, preserve source bytes,
and make zero Stockfish calls. All eight tests pass locally. Full Windows/
Linux CI with that final fixture is linked in the task's delivery and is
also visible on the branch's
[workflow page](https://github.com/sirslice71/Coach-Chess-Engine/actions/workflows/coach4-datagen.yml?query=branch%3Acodex%2Fcoach4-datagen).

Only authorized optional calibration knots/provenance were published.
No production datasets were relabelled; no training or net matches started.
The two-game CI datagen regression is synthetic smoke only, not a strength test.
