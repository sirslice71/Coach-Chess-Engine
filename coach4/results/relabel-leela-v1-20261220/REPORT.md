# Symmetric Raw-CP Relabel And Guarded Mixed Test

Branch codex/coach4-datagen only. Engine search/evaluation code untouched.
Training remains HOLD. No training or strength games are started by this task.

Map: coach4/datagen/maps/leela-raw-cp-v1.tsv, 17 odd-symmetric knots.
The original holdout model and provenance are beside it, retained under ODbL.
At common magnitudes (rank-paired mean abs x), average F(x) and -F(-x), insert
(0,0), mirror. Interpolate linearly and extrapolate with the end segment's slope.
Round away from zero and clamp AFTER mapping, raw modes default cap 2500.
The changed symmetric map is rechecked separately, not presumed equal to the
earlier asymmetric-map result. No additional source FENs are published.

Mate fields sf_mate_white/raw_stockfish_mate_white or mate-like raw sentinels
|raw|>=20000 go directly to signed cap. Scores remain White-relative.
Non-mate sampling cutoff rules are unchanged. The real source has no mate rows.

--uniform-weight overrides disagreement duplication, preserves diagnostic
differences, writes one row per unique position and declares that policy.
New output only; source must validate and is locked. Every source file,
including the Windows lock through its owning handle, is SHA-checked before
and after; source-byte changes fail completion. No Stockfish processes.

A mandatory independent second pass picks min(1000,total) distinct random
source rows, reloads the map, recomputes labels/weights and checks output.
Seed, counts and result are saved in SELF-CHECK.json and RUN-SUMMARY.txt.
Failure leaves INCOMPLETE. The complete checker still validates every row.

RELABEL-STATS.txt/JSON report unique rows, cap share, weight-2 share,
mean |label| by the exact label_cap_check signed bins:
(-inf,-1000],(-1000,-600],(-600,-400],(-400,-250],(-250,-150],
(-150,-100],(-100,-50],(-50,-25],(-25,0],(0,25],(25,50],(50,100],
(100,150],(150,250],(250,400],(400,600],(600,1000],(1000,+inf).
Breakdowns include side to move and total BOTH-colour non-pawn material
N=3, B=3, R=5, Q=9 (pawns/kings 0), bands >=24 / 12-23 / <12.
They report mean(label)-mean(coach_cp_white) and ratio of the means,
not mean individual ratios. Zero denominator => N/A; no STM sign flip.

Muse 43: Python --latest now skips old schemas/units, zero-game or malformed
checkpoints, and training-only copies, like the PowerShell resume selector.
A corrupt nonzero-game eligible run still fails validation, not silently skipped.
Generator cap share is scanned from committed score bytes only at final summary,
including resumed older checkpoints; it ignores uncommitted crash tails.
No per-search, evaluation or clock changes; reporting adds one final I/O scan.

## Mixed Trainer (Approval Required)

--selfplay <text> enables a bounded two-source record mixer; --selfplay-share
defaults to 0.10 only in that mode. It mixes training RECORDS, not file counts
or concatenated dataset bytes. Uniform weights avoid duplicating compressed
Coach scores. Unmixed training is unchanged. Bullet remains pinned to the same
revision, with its existing reader trait used directly. No copied GPL engine code.

q1536 test: hidden 1536, QB128, clip0.99, WDL0.3, LR0.001, 80 superbatches,
6 loader threads, one new test id. Mixed resume is refused for this first
experiment. A saved mix manifest records settings and source share.
Ten percent over 80 superbatches is about 800 million selfplay presentations;
with this small dataset that is heavy reuse. Inspect overfit/holdout behavior
and the net-vs-best result before drawing conclusions.

Both trainer CLI and CMD helper demand explicit approval for mixed training.
No GPU work is done in CI; CPU compile, strict Clippy and bounded-reader tests
check composition, cancellation and share validation. Match helper uses
8+0.1, 2000 opening pairs cap, concurrency18, Hash16, 8moves_v3, same engine
for both nets and existing SPRT. It reads current G:\coach4 BEST_NET at invocation
and disables promotion. Neither released nets nor BEST_NET are changed.

## Full CMD Commands

Update only after any generator using this worktree exits:

    cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen

First relabel (new output, uniform weights, no training):

    cd /d G:\coach4-datagen && coach4\pack\RELABEL_LATEST.cmd -Source G:\nnue-data\selfplay\run-20261220-003515-438 -Out G:\nnue-data\selfplay-relabel\run-20261220-003515-438-leela-v1 -RawCpMap G:\coach4-datagen\coach4\datagen\maps\leela-raw-cp-v1.tsv -LabelCap 2500 -UniformWeight

Only after Sir explicitly approves training:

    cd /d G:\coach4-datagen && coach4\pack\TRAIN_MIX_Q1536.cmd -SirApproved

After training completes, separate net-vs-best pack (not started automatically):

    cd /d G:\coach4-datagen && coach4\pack\RUN_MIX_NET_8s.cmd

No merge, tag, release or coach4/* pushes. Private full-data metrics remain local.

## Completion Evidence

Verified code 55df77ef8f3faad5392d39812a76004cdd2a1cc3; Windows/Linux green:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50677580303
Full 217 default + 266 datagen Rust tests per platform, strict Clippy,
format/dependency gates, 3 CPU trainer/mixer tests and strict trainer Clippy,
6 relabel tests including 1000-row sampling/tamper detection, 2 checker tests
including latest selection, 8 audit-statistics tests, PS7 and native Windows
PowerShell 5.1 helpers, complete synthetic lifecycle/legal replay and all
offline relabel variants. No CUDA training was run by CI.

The real requested uniform relabel was performed using this run's downloaded
offline tools after verifying every file SHA against the artifact manifest.
Output:
G:\nnue-data\selfplay-relabel\run-20261220-003515-438-leela-v1
Full-output checker passed, independent 1000-row self-check passed, and every
source file SHA was unchanged. No Stockfish calls, no training, no strength
match, no promotion. Source and shared PGN were not rewritten.
Private RELABEL-STATS.txt/JSON hold all raw-bin/phase/STM metrics;
SELF-CHECK.json preserves sampling seed; TOOL-MANIFEST.json and
EXECUTION-PROVENANCE.json preserve the exact tool provenance.
No private source FENs or full-data result tables were published.
The authorized knot table/provenance alone were committed, retaining ODbL.

The output already exists; do not rerun the named relabel or overwrite it.
Use the checker command to inspect it. Training remains HOLD until Sir's OK.
Default engine, version, released tags and all other branches untouched.
