# Coach 4 Self-Play: Schema 3 WDL Labels

Only codex/coach4-datagen. No engine search/evaluation changes.
HOLD TRAINING: the spread audit found nonuniform cross-engine score calibration.
Schema 3 format validity does not establish correct training targets. The audit's
suggested scalar is diagnostic, not an approved setting or permission to train.
Do not train on the earlier raw-SF-cp self-play data. Schema 2 and older are
refused by resume and the text trainer; automatic latest selection skips them.
The original Leela binpack input path remains supported, unchanged.

## Score Units

Stockfish 19 runs with UCI_ShowWDL=true. Its exact cp and WDL must be on the
same info row; missing/malformed WDL fails closed. Counts sum to 1000.
Swap W and L when Black is to move, giving White-relative W/D/L.

Expected score p = (W + D/2) / 1000, not decisive-only win probability.
Trainer target = sigmoid(cp / 400). Thus the label is:
cp = round(400 * ln(p/(1-p))), capped to [-1000,+1000].
p=0 and p=1 map directly to -1000 and +1000. No infinities enter the text file.
The pinned trainer SCALE=400 and default 0.3 game-result blend are unchanged. This maps a WDL expected score to the
scale the trainer already consumes; it does not claim SF and Leela are equally
calibrated or that a score is a material advantage.

Weighting is ON in the launcher by default. The chance used for disagreement
is sigmoid(clamp(cp,-1000,1000)/400), for both Coach and the converted teacher.
Duplicate twice only when the absolute difference is STRICTLY over 10 percentage
points (--disagreement-wdl 10 / -DisagreementWdl 10). -NoWeight disables it.
The old --disagreement-cp / -DisagreementCp options are deliberately refused.
Histogram buckets are [0,5],(5,10],(10,20],(20,40],(40,100] percentage points.
Raw SF cp and raw W/D/L are retained separately; nothing is silently reinterpreted.

Audit: with Sir's explicit permission, only the 4096-byte January prefix and 64
decoded rows are published under test-fixtures, retaining ODbL v1.0. CI uses sfbinpack 0.6.5 (the trainer's exact version). Sixty-four rows verify
side-to-move/White orientation; non-saturated scores also verify the sigmoid/logit
inverse. Mate-class rows in the extract are excluded by the original trainer's
score filter; endpoint probabilities are not inverted. That binpack stores
scores and results, NOT original Leela WDL, so this is a format/target-unit check,
not a statistical cross-engine calibration. See results/score-units-20261219.

## Sampling

Each game uses a random 16-ply 8moves_v3 line plus 0-2 legal random plies.
Before Coach plays, Stockfish scores the randomized start at the teacher budget;
reject mate scores or |raw SF cp| > 150, retry up to 128 starts, count rejects.
Accepted raw start scores are recorded in games-00.tsv.
Coach remains fixed at 5000 nodes (interior+quiescence), teacher at 50000 nodes.
One persistent SF19 process per worker, Threads 1, Hash 16; default 18 workers.

Quiet candidates exclude checks, captures/promotions, castling, a previous
capture/promotion and mate-class Coach scores. Every played position from the accepted start is checked in chronological
order, including tactical/ineligible positions. On the first |raw SF cp| >= 1000 (or mate),
stop keeping samples for the remainder of that game; record cutoff ply/counters.
The game still plays through its normal result/adjudication and remains fully
annotated in the PGN. Labels beyond the cutoff are NOT training data.
Worker-local and persistent dataset Zobrist dedupe remain active.
Result-less ply caps produce PGN Result * and no training rows.

## Data And Safety

metadata.json: schema 3, score_units wdl-logit-400-cap-1000-v1, net/teacher SHA,
saved immutable label policy. Output is Bullet text FEN | training_cp_white |
result_white. scores-00.tsv includes Coach cp, converted teacher cp, raw teacher
cp, White W/D/L and disagreement points. games-00.tsv includes start SF cp and
sampling cutoff. Net snapshot, book snapshot, checkpoint and Zobrist index remain.
Trainer requires matching schema/units, COMPLETE and no INCOMPLETE for EVERY
text input. Default WDL labels are capped at +/-1000; explicit raw-cp copies
validate and use their declared cap.

Timed/position limits, Ctrl+C and STOP halt dispatch, drain games/labels/PGN,
flush and mark COMPLETE. Caps can overshoot while in-flight work finishes.
RUN-SUMMARY.txt preserves the exact final console block, including counts/rates,
win-chance histogram, skipped starts, cutoffs, hashes and PGN path.
Handled failures after ownership say INCOMPLETE; refused preflight does not
overwrite good data. Abrupt kill/disk failure cannot guarantee cleanup.

ACTIVE_RUN.txt beside run folders contains the absolute active folder from
DATAGEN_READY to handled exit, protected by an OS lock. STOP in that folder
takes the same graceful drain path, then is removed; final reason stop-file.
SIGTERM/SIGHUP are handled on Linux. Windows console close is OS-time-limited:
use STOP/Ctrl+C and WAIT for COMPLETE before closing the console.
Progress every 60 seconds reports session unique positions/hour and an ETA to
the first time/position dispatch threshold, with extra drain time excluded.

Resume validates schema, snapshots, net/teacher/book hashes, saved policy.
All committed file lengths are checked before crash-tail truncation. PGN lock
is acquired before touching a dataset. Shared annotated PGN uses a durable
pending journal to recover torn writes on restart, not physically atomic append.
Each ply's sf/coach comment remains raw White-relative cp for game inspection;
training conversions live in TSV/text, not in those historical PGN comments.

## Full CMD Commands

Wait for any running old generator to exit before updating. Do not switch the
G:\coach4 checkout another session uses. Existing separate worktree:
```cmd
cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen
```

Copy/discover the book once; preserves an existing copy:
```cmd
cd /d G:\coach4-datagen && coach4\pack\COPY_DATAGEN_BOOK.cmd
```

Start a NEW schema 3 dataset for 30 minutes:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30
```

Five-minute active-window benchmark:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN_BENCH.cmd
```

Resume latest nonzero-game schema 3 dataset for another 30 minutes:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RESUME_LATEST.cmd -Minutes 30
```

Validate latest run (fails on old schema, missing PGN or corrupt data):
```cmd
cd /d G:\coach4-datagen && coach4\pack\CHECK_DATAGEN_RUN.cmd -Latest
```

Stop active generation; wait for its COMPLETE summary:
```cmd
cd /d G:\coach4-datagen && for /f "usebackq delims=" %R in ("G:\nnue-data\selfplay\ACTIVE_RUN.txt") do type nul > "%R\STOP"
```

Defaults: worktree G:\coach4-datagen, data G:\nnue-data, BEST_NET
G:\coach4\coach4\pack\BEST_NET.txt, shared PGN G:\nnue-data\selfplay\coach-selfplay.pgn.
Stockfish 19 official universal build is auto-cached/verified in stockfish-19.
No separate SF19 AVX2 ZIP exists. Automatic discovery refuses ambiguous EXEs;
explicit -Stockfish chooses. Net paths resolve beside BEST_NET first; hashes print.
Do not run training until a schema 3 run passes the checker and its quality is
reviewed. CUDA training and a real-net PC benchmark are NOT run by CI.

## ACTIVE_RUN Preflight And PGN Label Reuse

The ACTIVE_RUN OS lock is now acquired BEFORE Dataset::open, like the shared
PGN lock. Acquisition does not publish a path or create a run folder; the path
is still published only at DATAGEN_READY. A losing new run leaves no skeleton;
a refused resume preserves all existing files, COMPLETE and RUN-SUMMARY.txt.
Unpublished lock cleanup never removes another/stale pointer.

Within one game, PGN annotation reuses the first computed SF label for a board
position (pieces, side to move, castling and en-passant identity). This cache
is primed by accepted-start and chronological labels and is discarded after
the game. CP, WDL and mate fields are reused together; failed queries never
populate it. A cached annotation is an earlier position estimate, not a fresh
halfmove-clock-sensitive evaluation. Terminal mate/stalemate/rule-draw values
are resolved before the cache. Training labels and the chronological sampling
cutoff remain ply-specific and are NEVER replaced by this annotation cache.

After any active generator exits, update from any Command Prompt:
```cmd
cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen
```

Start a new schema 3 run:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30
```

Validate the latest run:
```cmd
cd /d G:\coach4-datagen && coach4\pack\CHECK_DATAGEN_RUN.cmd -Latest
```

## Spread-Sampled Leela Scale Audit (Before Training)

No self-play games or training run. The standalone GPL binpack decoder indexes
BINP headers and reservoir-samples quiet, non-mate entries from up to 128 evenly
spaced chunks (about 32 samples/chunk). It matches the trainer's quiet filter
and score limit. The 2,000-position CSV remains local; it is NOT authorized for
GitHub. Only the separately authorized 4 KB/64-row test fixture is public.
SF19 uses 1 thread and Hash 16 per audit worker, WDL on, 50,000 nodes/position,
fresh newgame/hash per position. Default 4 audit workers; lower while busy.

Fit direction: x = new schema-3 label, y = Leela score. Through-zero slope
sum(x*y)/sum(x*x) is therefore a multiplier toward Leela. Also report a linear
fit/intercept/RMSE, signed median Leela/new ratios by |Leela| bucket, zero
denominator and opposite-sign counts, and saturation shares. The suggestion
uses central unsaturated pairs (|Leela|<=1000, |new|<1000), not a clipped-tail
regression. 0.9..1.1 means approximately one; suggestions never change defaults.
Different engine choices/search quality can affect the fit, not only units.

Full CMD command:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_LEELA_SCALE_AUDIT.cmd -Positions 2000 -Workers 4
```

Equivalent direct datagen mode (after building the current datagen binary):
```cmd
cd /d G:\coach4-datagen && coach3\target\release\coach4-datagen.exe --leela-scale-audit G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack --positions 2000
```

## Opt-In Label Scale And Offline Relabel

--label-scale / -LabelScale is explicit, default 1.0; range 0.01..100, finite.
Label = clamp(round(400 * label_scale * logit(SF expected score)), +/-1000).
The multiplier is stored in immutable policy; resuming with a different value
is refused. Old schema-3 metadata without the field means 1.0. No playing-engine
search/evaluation, trainer SCALE, or default multiplier changes automatically.

Chance-based weighting now uses sigmoid(clipped_cp/(400*label_scale)) for both
Coach and teacher, keeping its percentage-point units consistent with that
declared score calibration. Default 1.0 reproduces previous labels and weights.
One multiplier may not align every bucket: audit first, do not treat a printed
suggestion as permission to train.

Offline relabel writes a NEW training-only folder from the stored raw W/D/L,
without any Stockfish searches. It recomputes labels, duplicate weights, chance
histogram, TSV/text, checkpoint lengths and stats. Source is locked and remains
unchanged; existing outputs are never overwritten. It preserves dataset/game IDs
for PGN membership and refuses resume of the training-only copy (new generation
must use a fresh dataset with the desired factor). The original source must be
COMPLETE and pass validation. No schema-2 conversion is allowed.

A neutral-scale example that does not silently adopt an audit recommendation:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30 -LabelScale 1
```

Offline rewrite example with the neutral multiplier, after source completion:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RELABEL_LATEST.cmd -LabelScale 1
```

## Muse 42: Exact Teacher And Additional Calibration Views

The audit uses the production Rust Stockfish teacher and schema-3 converter,
not python-chess's final info score. Final bound rows cannot replace exact
labels. The packaged executable, decoder, leela_scale_audit.py and
scale_statistics.py run together from the extracted folder or any other cwd.
Source launchers build the datagen bridge first; packaged tools need Python 3
standard library and SF19, not a repository, Cargo or python-chess.

Every audit saves AUDIT-SUMMARY.txt in addition to CSV/JSON. It prints ratios
binned by BOTH |Leela| and |new label|, signed and absolute expected-score
percentage-point differences, and a 17-knot weighted isotonic-binned monotone
candidate with in-sample and whole-chunk-held-out RMSE/MAE against a single slope.

Leela chance uses the producer-linked NNUE export relation
cp=round(660.6*Q/(1-0.9751875*Q^10)), inverted numerically; p=(1+Q)/2.
This is NOT Leela's displayed-centipawn tan formula. Binpack stores no original
Q/WDL or converter revision, so the pipeline-based interpretation is explicit,
not a claim of embedded provenance. New chance is sigmoid(capped label/400).
"Chance" means expected score, not decisive-only win probability.
Sources, methods and limitations: results/muse42-scale-audit-20261220/REPORT.md.

No calibration is applied; HOLD TRAINING. Exact format parity does not prove
SF and Leela expected scores are calibrated. Rounded WDL/capped labels lose
information; a learned map cannot recover individual positions' missing values.

Read-only audit from any Command Prompt:

    cd /d G:\coach4-datagen && coach4\pack\RUN_LEELA_SCALE_AUDIT.cmd -Binpack G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack -Positions 2000 -Workers 1

## Raw-CP Audit And Offline Relabel

The audit also fits Leela cp vs raw SF19 cp with the SAME held-out chunks,
through-zero/linear/17-knot maps and residuals in native Leela expected-score
space. It saves raw-cp-monotone-map.json with an explicit raw-cp input identifier.
Do not use a WDL-label knot table as a raw-cp map.

Offline relabel requires exactly one of -LabelScale (existing WDL transform),
-RawCpScale or -RawCpMap. Raw modes default to cap 2500; -LabelCap explicitly
permits 1..10000. It does not change live datagen defaults or trainer SCALE.
Raw copies have separate score_units and embedded transform/cap metadata,
are validated before COMPLETE and cannot resume generation. Mates/post-cutoff
scores remain excluded; raw cp and W/D/L audit columns are preserved.
Weights use the declared target scale/cap, matching the trainer's sigmoid scale,
not a claim of true win-probability calibration. Original datasets stay unchanged.

Mechanics example only; no proposed calibration is silently accepted:

    cd /d G:\coach4-datagen && coach4\pack\RELABEL_LATEST.cmd -RawCpScale 1 -LabelCap 2500

HOLD TRAINING until Sir approves the calibration after reviewing held-out error.

## Symmetric Leela V1 Relabel And Muse 43

The committed maps/leela-raw-cp-v1.tsv is the explicit 17-knot odd-symmetric
candidate, with source model, derivation and ODbL provenance beside it.
Interpolation and end-segment extrapolation are linear; rounding/clamping comes
last. Raw modes default cap 2500; mate-like |raw|>=20000 or explicit White mate
fields map straight to signed cap. Non-mate source cutoff rules stay unchanged.
--uniform-weight / -UniformWeight disables duplication for the first experiment.
No source is overwritten; existing output folders are refused.

RUN-SUMMARY.txt includes cap share. RELABEL-STATS.txt/JSON contain the original
label_cap_check signed raw-cp bins, phase/side breakdowns, mean |label|,
mean(label)-mean(coach), and ratio of means (N/A at zero denominator).
All values stay White-relative. Phase uses BOTH-colour N=3 B=3 R=5 Q=9,
with bands >=24 / 12-23 / <12, pawns/kings excluded.

Before COMPLETE, a mandatory independent second pass reloads the map and checks
1000 distinct random source rows (or every row if smaller), labels AND weights.
SELF-CHECK.json records seed/result, and the console and saved summary print it.
Every source file is byte-hashed before/after, including the Windows lock using
its owning handle. Checker still validates the full output.

Python --latest now skips schema 2, malformed/zero-game checkpoints and
training-only copies like the PowerShell resume selector. Generator summaries
scan ONLY committed TSV bytes for cap share, including older resumed runs;
no search, evaluation, clocks or engine defaults change.

First relabel command (the named output must not already exist):

    cd /d G:\coach4-datagen && coach4\pack\RELABEL_LATEST.cmd -Source G:\nnue-data\selfplay\run-20261220-003515-438 -Out G:\nnue-data\selfplay-relabel\run-20261220-003515-438-leela-v1 -RawCpMap G:\coach4-datagen\coach4\datagen\maps\leela-raw-cp-v1.tsv -LabelCap 2500 -UniformWeight

Validate an already completed output instead of rerunning the relabel:

    cd /d G:\coach4-datagen && python coach4\datagen\check_run.py G:\nnue-data\selfplay-relabel\run-20261220-003515-438-leela-v1

## Fine-Tune Test: HOLD TRAINING

Sir rejected the old TRAIN_MIX_Q1536 preset (roughly 1300 reuses per row).
Do NOT run that historical launcher. Plan: collect 2-3 nights first, then
approve this short, paired fine-tune experiment separately. Nothing here
starts training or matches automatically. Existing generator/trainer/engine
defaults and the active calibration map have NOT changed.

### Checkpoint Initialization

--init-from loads only optimiser_state/weights.bin into a fresh trainer.
It does NOT load Adam momentum/velocity and does not resume the old schedule.
The new id starts at SB1 of N with its own cosine curve. --resume is mutually
exclusive; --start other than 1 is refused. Width, QB and output clip must match.
EVERY saved checkpoint now gets shape.json in its own folder immediately at
the save callback, including ordinary, resumed and fine-tune runs and arbitrary
--out locations. Fields include hidden/width, qb, l1_clip, Chess768 input layout,
all original base/self-play data paths with SHA-256, trainer build commit and
dirty state, and raw/quantised/optimiser-weight SHAs. Data files are hashed ONCE
before training per invocation (Jan+Feb is about 17 GB), not at each save; keep
them immutable during a run. The build commit is embedded when compiling,
not guessed from the working tree at checkpoint-save time. Source archives
without Git or a supplied COACH_DATAGEN_COMMIT explicitly record unknown.

A legacy checkpoint without clip metadata is still refused unless it matches
the existing explicitly hash-pinned q1536-w30-sb80-80 profile, or gets a verified
shape.json using the tool below. No shape guard or training approval is bypassed.
CPU tests compare loaded float bits and pre-training forward evaluations.

### Verified Metadata For Older Checkpoints

This command verifies only checkpoint files and writes shape.json; it never
trains, searches or starts matches. Width, QB and Clip are explicit declarations:

```cmd
cd /d G:\coach4-datagen && powershell.exe -NoProfile -ExecutionPolicy Bypass -File coach4\pack\make_shape_json.ps1 -Checkpoint G:\nnue-data\checkpoints-night\q1536-2m-sb160-160 -Width 1536 -QB 128 -Clip 0.99
```

It builds a separate CPU-only verifier when -Trainer is omitted, without
overwriting the CUDA trainer. It refuses existing shape.json, wrong raw or
quantised sizes (including 64-byte padding), a wrong QB tag, any disagreement
with optimiser tensors, output weights outside the declared clip, or ANY byte
difference from Bullet's exact re-quantisation (including padding). It also
compares raw and dequantised scalar Chess768 SCReLU evaluations on six fixed
FENs, both sides to move and mixed material. Each must differ by at most 25 cp
to allow quantisation rounding; every evaluation and error is saved. A failed
check writes no shape.json and leaves all binary files unchanged.

Clip compatibility and matching evaluations do NOT prove historical optimizer
settings. Backfilled metadata marks clip as user-declared, not inferred.
Historical data files and trainer commit are not recoverable from weights:
without explicit evidence they are empty/null, and the verifier's build commit
is separately recorded. Optional -DataFiles accepts a '+'-joined known data
list and hashes each file; -TrainerCommit accepts a known full 40-digit original
build commit. Do not substitute a later promotion commit.

With the two known training files recorded as well (this hashes both files):

```cmd
cd /d G:\coach4-datagen && powershell.exe -NoProfile -ExecutionPolicy Bypass -File coach4\pack\make_shape_json.ps1 -Checkpoint G:\nnue-data\checkpoints-night\q1536-2m-sb160-160 -Width 1536 -QB 128 -Clip 0.99 -DataFiles G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack+G:\nnue-data\test80-2024-02-feb-2tb7p.min-v2.v6.binpack
```

Choose one command, not both: the tool never replaces an existing shape.json.
Neither production command was executed during this change. HOLD TRAINING
and separate -SirApproved gates remain in effect.

### Filtering And Pools

--max-abs-raw N / -MaxAbsRaw excludes |raw_stockfish_cp_white| > N;
all mate rows are excluded whenever the option is present. Boundaries are
inclusive, so -400 and +400 are kept at N=400. Filtering updates text, TSV,
Zobrist rows, checkpoint counts, metadata and RUN-SUMMARY together; copies
the game ledger for PGN membership; never changes the source or calls SF.
Kept/dropped/mate counts and filter N are recorded.

Repeated --selfplay flags and '+'-joined paths form ONE cyclic row pool,
not equal shares per file. The mix manifest records each original file's
SHA-256 and row count. Expected passes per row are printed as
share * superbatches * 100,007,936 / pool_rows. One million filtered rows
at 3%, SB8 means about 24.00 passes, not 1300. Do not confuse weighted
training records with new unique positions.

### V2 For The Fine-Tune (Sir, Dec 22)

The fine-tune uses the V2 win-chance map only. V1 files stay for reference,
but TRAIN_FINETUNE_TEST refuses a V1-relabelled pool with a message to
relabel it. Pools are named <run>-leela-v2-raw400.

Relabel EVERY finished self-play night under G:\nnue-data\selfplay with V2,
uniform weights, |raw| <= 400 and mates excluded. A night that already has a
finished V2 pool is reported, not redone; an unfinished pool in the way is
refused, never overwritten. Prints rows kept, dropped and mates per pool and
the total. No Stockfish, training or matches:

```cmd
cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen && coach4\pack\RELABEL_FINETUNE_ALL.cmd
```

After a single new night, RELABEL_FINETUNE_LATEST.cmd does the same for the
newest finished run only (-Source picks another run):

```cmd
cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen && coach4\pack\RELABEL_FINETUNE_LATEST.cmd
```

Earlier V1 example (reference only; the fine-tune now refuses V1 pools):

```cmd
cd /d G:\coach4-datagen && coach4\pack\RELABEL_LATEST.cmd -Source G:\nnue-data\selfplay\run-20261220-003515-438 -Out G:\nnue-data\selfplay-relabel\run-20261220-003515-438-leela-v1-raw400 -RawCpMap G:\coach4-datagen\coach4\datagen\maps\leela-raw-cp-v1.tsv -UniformWeight -MaxAbsRaw 400
```

Use EITHER command for that source, not both. No production relabel was run
for this change. The original unfiltered COMPLETE copy is still valid.
Python check_run.py --latest now also requires COMPLETE and no INCOMPLETE;
a newer unfinished folder cannot displace a finished run.

### V2 Curve (selected for the fine-tune Dec 22)

maps/leela-raw-cp-v2.tsv uses the same frozen 1587 fit / 412 held-out rows.
V1's 17 distinct-raw-cp bins keep tied values together. V2 averages
sigmoid(Leela_cp/400) per bin, weighted isotonic-pools adjacent violations,
takes 400*logit with p clipped to [0.0005,0.9995], then applies V1's odd
symmetrization. End interpolation/extrapolation stays linear, cap last.
No holdout row is fitted. V2 is exported under ODbL with provenance; Sir
selected it for the fine-tune on Dec 22. These numbers compare the rounded/capped2500 maps:

| Metric, 412 held-out rows | V1 | V2 |
| --- | ---: | ---: |
| Requested sigmoid(cp/400) win% RMS, pp | 3.711414 | 3.405581 |
| Producer-native Leela Q win% RMS, pp (continuity metric) | 4.173469 | 4.090065 |

The requested sigmoid target differs from the producer-native inverse used
by the earlier 4.17 pp report. Do not compare the first row to that old number.
This is calibration evidence, not playing-strength or a training approval.

Reproduce the optional map from the existing private audit without SF searches
(the new output directory must not exist):

```cmd
cd /d G:\coach4-datagen && python coach4\datagen\fit_win_curve_v2.py --csv G:\nnue-data\leela-scale-audit\muse42-2000-be73048-analysis\leela-scale-audit.csv --audit G:\nnue-data\leela-scale-audit\muse42-2000-be73048-analysis\audit.json --v1-map coach4\datagen\maps\leela-raw-cp-v1.tsv --out G:\nnue-data\leela-scale-audit\v2-win-curve
```

### Approved Runs Only, Not Yet Authorized

TRAIN_FINETUNE_TEST.cmd discovers ALL eligible COMPLETE, uniform-weight,
V2 raw400 relabelled runs under G:\nnue-data\selfplay-relabel, sorted by
name. It refuses duplicate dataset ids; unfiltered runs, V1 pools, other maps,
unfinished/empty runs are skipped with a printed reason (an explicit
-SelfplayFiles member that is not V2 refuses the run). Explicit -SelfplayFiles takes a
'+'-joined pool and refuses any invalid member rather than silently dropping it.
The console prints each source; the trainer manifest preserves hashes/counts.

Both test ft-q1536-2m-self3-v2 and control ft-q1536-2m-self0-v2 initialize from
G:\nnue-data\checkpoints-night\q1536-2m-sb160-160 (the Dec 21 promoted best,
coach4/nnue 878c44b). The default -LeelaData is the same two-month pool:
G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack+
G:\nnue-data\test80-2024-02-feb-2tb7p.min-v2.v6.binpack, passed as one
'+'-joined trainer argument. Every part must exist as a file; empty or missing
members refuse the run. -LeelaData can explicitly select another complete pool.

Before builds and again after each idle wait immediately before either
training run, the launcher prints and compares Checkpoint\quantised.bin's
SHA-256 with the file named on the FIRST line of
G:\coach4\coach4\pack\BEST_NET.txt. Relative best-net paths resolve beside the
pointer. A mismatch, missing target or empty first line refuses training;
no override bypasses the check. Today both quantised files have SHA-256
2e91e8c433132d4530661a6aff2315e459a01f873cf1a77b2f4a70965a71ec59.
A promotion while waiting is rechecked; it cannot silently initialize the
control from a checkpoint that is no longer best.
They run sequentially, 8 superbatches each, width1536, QB128, clip0.99,
WDL0.3, LR0.0001 cosine-decaying to 0.000000243, threads6,
seed20261220. Test uses 3% pooled self-play, control uses none.
Both use the same 256 MB Leela shuffle buffer. Important limitation:
the pinned Bullet Leela loader uses entropy and multithreaded conversion,
so its data order CANNOT be made identical by this seed. The seed controls
self-play staging and mixing only; identical starting weights are verified.
This is not a perfectly order-paired training experiment.

Both launchers require -SirApproved BEFORE any build or filesystem change
and wait while fastchess, trainer or datagen is running. Existing ids are
never overwritten. Training output goes to G:\nnue-data\finetune-tests.

ONLY after Sir approves training:

```cmd
cd /d G:\coach4-datagen && coach4\pack\TRAIN_FINETUNE_TEST.cmd -SirApproved
```

Explicit single-source training example, also approval-only:

```cmd
cd /d G:\coach4-datagen && coach4\pack\TRAIN_FINETUNE_TEST.cmd -SirApproved -SelfplayFiles G:\nnue-data\selfplay-relabel\run-20261220-003515-438-leela-v2-raw400\positions-00.txt
```

ONLY after both nets exist AND Sir separately approves matches:

```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_FINETUNE_MATCHES_8s.cmd -SirApproved
```

Each pack uses 8+0.1, at most 2000 opening pairs/4000 games, Hash16,
8moves_v3, concurrency18, existing normalized-Elo SPRT 0..10, alpha/beta .05,
and NoPromote. It freezes one snapshot of G:\coach4's current BEST_NET
for both packs. Both rows are logged as "fine-tune test" in
coach4\pack\history\ELO-HISTORY.csv/.txt. The side-by-side summary and
test-minus-control Elo/error go to G:\nnue-data\finetune-tests\FINETUNE-MATCH-SUMMARY.txt.
The approximate 95% error uses quadrature of the two independent estimates;
shared openings/covariance and SPRT stopping are not modelled. This is NOT
a direct test-control match, or a promotion decision.

Neither training nor match launcher has been executed.
