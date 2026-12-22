# Exact NNUE SIMD and lazy accumulators

Base: `878c44b6622a3f80d613e663a85ae867334aa40c` on coach4/nnue.
No search, evaluation weights, clock policy, training or match changes.

## Forward and SEE speed follow-up

Baseline: 06ee4c7cc4b91e3ac2a0052c3c17d15024f27090.

The feature transform stores [768,H] i16 weights plus [H] bias and keeps two
[H] accumulators. Backend::dot previously computed one perspective at a time:
clip each activation to 0..255, square, multiply by its output weight, sum i64.
The output layer has [2,H] weights and one scalar bias. The frozen v4.0.0 net
has H=1536 (3072 output terms), QA=255 and QB=128. This is SCReLU, not an
ordinary linear dot on the raw accumulator; final division/truncation is unchanged.

dot_pair now streams both halves in one AVX2 loop, clipping in registers,
using mullo_epi16(y,w) then madd_epi16(yw,y) for validated |w|<=127. It creates
no activation buffers. Blocks of 1024 hidden lanes put at most 256 terms in
an i32 lane: 256*255^2*127=2,114,092,800, below i32::MAX. Larger weights up
to 4096 use a fused i32 multiply path and 32-hidden-lane blocks, also safely
bounded before widening to i64. Horizontal reduction stays in registers.
Unaligned access, tails, both STM orientations and scalar fallback are tested.

SEE now holds native piece bitboards, a shrinking occupancy, and incremental
target attackers. Removing an attacker reveals only its affected diagonal or
straight x-ray. Equal-valued attackers retain the exact Coach2 pawn/knight/ray
order; the original pin and king-recapture semantics are deliberately unchanged.
No king-legality or later-pawn-promotion correction is bundled into this work.
Exact swap-list scores remain mandatory for ordering. Threshold-only callers
can exit once the alternating stop/capture Boolean minimax is decided; an early
threshold witness is never used as an exact ordering score.

Frozen see_reference.rs is the independent per-call oracle. Diagnostic build
coach4-see-verify compares every exact score and threshold predicate against it;
seecheck reports compared-call counts. The Windows/Linux oracle jobs run search37
and RC57 with HCE/NNUE and NNUELazy OFF/ON and compare full search outputs too.
Release unit tests also compare deterministic legal position walks, including
promotion, en passant, castling, pins, equal attackers and threshold boundaries.

Diagnostic coach4-see-reference selects the old SEE for forward-only timings;
coach4-dot-reference retains the old per-perspective dot as an arithmetic rollback.
Neither feature is default. verify.py and profile.py measure three stages on
the same host/net/flags: baseline, new forward plus reference SEE, and both new.
Every stage has eager/lazy rows. Speed builds have no counters; the separate
profile build reports actual evals, sampled ns and ns/eval at all three stages.

## Selection and defaults

- `coach4-nnue`: runtime AVX2 detection once per loaded net. Non-x86 and
  CPUs without AVX2 use the original portable Rust kernels.
- `coach4-nnue-scalar`: force the original Rust path for diagnostics.
- `setoption name NNUELazy value true`: queue feature deltas until evaluation;
  check option **false by default**. The old lazy build feature is removed.
- The same executable runs eager/lazy; the scalar diagnostic build also supports
  both settings. Only the new option advertisement differs in UCI transcripts.
- `Network::backend()` reports the selected backend to diagnostic tools.

The main engine retains `forbid(unsafe_code)`. The small private MIT crate
`coach3/nnue-kernels` owns the architecture intrinsics, runtime CPU gate and
checked slice boundaries. Its backend flag is private, so safe callers cannot
request AVX2 on unsupported hardware. There are no new registry dependencies.

## Exact arithmetic

Feature refresh/add/sub and fused quiet/capture/castle updates use unaligned
256-bit loads/stores and wrapping `vpaddw`/`vpsubw` in both perspectives.
There is no saturating accumulator arithmetic. Scalar tails handle any length.

The small-weight forward path clips signed i16 activations to [0,255], then
uses `vpmullw` and `vpmaddwd`. With |weight| <=127, activation*weight fits i16.
It accumulates at most 128 terms before widening signed lane sums to i64.
The wide path supports every accepted output weight (+/-4096), widening to
i32 before multiplying and widening every product to i64 before accumulation.
The existing output bias, QB tag, division order and truncation are unchanged.

The forced scalar backend preserves the original Rust loops. LLVM may still
auto-vectorize those loops; "scalar" is not a promise of scalar-only machine code.

## Lazy state

Each pending frame stores at most two removed and two added features. On demand,
the stack walks back to the latest computed frame, applies the deltas forward,
and marks those frames computed. Null moves queue a zero delta. Pop discards a
pending branch; reuse always resets its metadata. Clone owns independent buffers.
Network replacement refreshes the entire attached board stack as before.
The setting survives position/newgame/Hash/net changes. Switching off computes
pending frames before discarding delta metadata. Switching on marks all existing
eager frames computed. This exact implementation switch does not clear TT,
correction history or evaluation caches, since their values remain valid.

Quiet (one add/one sub), capture (one add/two subs) and castle (two adds/two subs)
were already fused at 89bb4c8: one pass per perspective, with each output lane
stored once. Eager push_update and lazy materialize call the same Network::update.

`NnueStack::evaluate` and `Pos::nnue_eval` now borrow mutably so materialization
uses normal exclusive Rust ownership, not interior mutability or unsafe pointers.
The low-level `top()` requires a computed frame; diagnostic callers first call
`materialize()` or `evaluate()`. The original writable `push_copy()` remains eager.
Debug position invariants deliberately materialize for their full-refresh check;
release builds realize only when evaluation requests the accumulator.

## Gates and measurement

The Windows/Linux workflow runs full unfiltered release tests and strict Clippy
for the unchanged default, AVX2, forced scalar, plain
search and NNUE-only builds. The kernel crate also has independent arithmetic tests (i128
oracle, overflow, clipping, unaligned access, tails, bad lengths, dispatch).

The proof driver is shared with the untouched base checkout. It compares the
22 frozen NNUE FENs plus search37 and RC57 (116 rows), including every i16 in
both accumulators, and runs the existing deterministic make/undo position walk.
All existing search37, clock815, virtual-clock280 and UCI327 comparisons run
with both HCE fallback and the frozen NNUE net. RC57 and search37 additionally
compare bestmove, score, depth, nodes, bounds and legal PVs over native UCI.
Only the lab's temporary diagnostic adapter adds net attachment hooks; its HCE
output is checked against the untouched original lab. No engine fixtures change.

The net is the exact resource from the published Coach 4.0.0 executable:
exe SHA-256 `dcbd2064dc9ef259c52e9c9963a25744b51ccebcb65af52dd8aaef306e06a0ac`,
net SHA-256 `a7109845c620f5dce797ecf2dc71b2fe0d9403494efaaf23df4a9bf050e43d99`.
It is downloaded only in CI, not committed. Synthetic tests also cover widths
16 through 4096, full-range wrapping feature weights and wide output weights.

Speed uses the same release/ThinLTO x86-64-v3 flags for all builds, without PGO,
Hash 16 and one native thread. Bench is the first 10 frozen search37 positions
at requested depth 10, four alternating repeats. Startpos `go movetime 10000`
uses three alternating repeats with OpeningVariety off and otherwise unchanged
clock/stop rules. Actual wall durations and stop telemetry are recorded.
NPS uses the existing main-search node counter (not quiescence leaf nodes).
Timings include UCI transport and are descriptive CI measurements, not Elo,
confidence intervals or a guarantee of the same gain on another CPU.

All raw equality and timing results are CI artifacts; `summary.json` includes
the engine commit, CPU/OS/compiler, net provenance, checks and speed table.
No training or engine-vs-engine matches are started by this workflow.

## Review 48 follow-up

RUN_NNUELAZY_CHECK.cmd was absent at 9b446785. The new launcher delegates to
the existing run_pack.ps1: one generic executable, NNUELazy on versus off,
Hash 16 and the same frozen best net. It requires -SirApproved before playing,
waits for three idle minutes before building and again before playing, and reads
BEST_NET.txt only after the final wait. Defaults are 10+0.1, 750 paired starts
and concurrency 4. No promotion is performed.

The build unsets RUSTFLAGS and Cargo's encoded/build/target Rust flag overrides,
restores the caller environment, and refuses injected CPU/feature flags from
Cargo configuration. BUILD-RECORD.json records exact Cargo arguments, compiler,
commit and exe SHA-256; build.log retains verbose rustc invocations. The record
sits above the runner's PGN/results subfolder. Only verify.py and profile.py
select x86-64-v3 as CI diagnostics; user launchers are generic.

Future approved check from cmd.exe:

```bat
cd /d G:\coach4-nnue-simd && coach4\pack\RUN_NNUELAZY_CHECK.cmd -SirApproved
```

Kernel wide/small weight invariants are release assertions checked once at net
load, after malformed-file error handling. PendingFrame rejects more than two
adds/subs in release mode instead of truncating. Wide scalar dots include all
remainder lanes. Release tests exercise guards and tails.

The speed job also builds 9b446785 with identical flags/net on the same host.
review48BeforeAfter records alternating eager/lazy medians and measured ranges,
not an asserted significance or Elo gain.

## Linux profile

A separate CI job samples startpos `go movetime 10000` with lazy off and on.
It uses perf user CPU-clock at 499 Hz and DWARF inline callchains, after engine
setup. Top ten functions are leaf/self shares weighted by sampling period.
Subsystem shares classify leaf symbols and are exclusive. Move ordering includes
SEE. Generic helpers and search-inlined TT/order work remain other/unresolved,
so these are directly attributed self-time shares, not inclusive subsystem cost.
The report uses perf report's exact period/sample columns for every sampled IP;
it does not drop samples whose DWARF callchain cannot be completely unwound.
The raw stacks and perf report are artifacts; no estimated attribution is used.
Profiling builds add debuginfo and frame pointers; NPS runs do not, so their
timings are independent. Both use the frozen release net, Hash 16, one thread.
Profile-only feature coach4-nnue-profile adds thread-local counts of actual NNUE
forward calls (not cache hits). It is absent from normal and speed builds.
Every profile setting prints eval count, total sampled nanoseconds, and each
subsystem's percentage, sampled nanoseconds and sampled nanoseconds per eval.
