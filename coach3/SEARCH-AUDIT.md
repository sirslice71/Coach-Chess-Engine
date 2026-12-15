# Next Search-Speed Targets

Date: 2026-12-14. Static audit plus existing counter evidence only.
No new engine searches, timed benchmarks or tournaments were needed for this
audit. These are hypotheses, not accepted candidates or measured speed gains.
The cached-ordering candidate still needs its idle-machine timing gate first.

## Evidence and Limits

Input: `artifacts/profile-candidate-d3.tsv`, 20 fixtures at depth 3.
SHA256: `06BE640826CA6F7C0F8D223D2E73612EB38EB8DF6089E3DBB8A289FC780420BD`.
Audited `src/search.rs` SHA256:
`66039D6CFD19BE71BA184F4602887286FD4BF90343828C487CAE3F68C93D92F7`.

| Counter | Total |
|---|---:|
| Search node visits | 171312 |
| Quiescence node visits | 168754 |
| Move-generation calls | 171332 |
| Generated legal moves | 5168940 |
| Evaluation calls | 168633 |
| Ordering calls | 91743 |
| Ordering keys after caching | 2321914 |
| TT hits | 423 |
| TT score cutoffs | 0 |

Quiescence accounts for 98.5% of node visits, not necessarily 98.5% of CPU
time. Kiwipete contributes 75.1% of all node visits. Removing it leaves 42591
visits, of which 40215 (94.4%) are quiescence. This supports investigating the
quiescence path across positions, not tuning exclusively to Kiwipete. Depth 3
is a shallow diagnostic, not representative evidence for all playing depths.
Existing component timings are ineligible while other matches run.

## Ranked Independent Experiments

### 1. Stop Sorting Quiet Moves That Quiescence Already Ignores

Location: `src/search.rs`, `quiescence`, currently around lines 455-458.
It sorts every legal move before skipping non-tactical moves outside check.
Proposed experiment: after existing terminal/draw/stand-pat checks, compact
the list to the existing `is_tactical` subset when not in check, then sort.
Do not filter check evasions, remove promotions or change en-passant handling.

Why this can preserve behavior: `ordering_key` defines a total order including
from/to/promotion tie breaks. Sorting a subset retains the same order as
sorting the full list and skipping other entries. The tactical predicate must
stay identical; this is not new capture pruning or a quiescence-depth limit.

Keep full legal-move generation before terminal tests. A position with legal
quiet moves but no captures is not stalemate. Do not replace that distinction
with an empty tactical list. Preserve mate-before-rule50 handling as well.

Gate: test the full-sort-then-filter sequence against filter-then-sort on
seeded walks and special-move fixtures, including in-check positions. Require
identical depth/nodes/score/bestmove/PV against the accepted previous build.
Count quiet keys avoided at actual quiescence ordering sites; the current
profile does not separate these from other ordering work. Then measure idle
uninstrumented timing with broad positions. No percentage gain is known yet.

### 2. Do Not Evaluate an Unused In-Check Stand-Pat Score

Location: `src/search.rs`, `quiescence`, currently around lines 445-452.
The function calls `static_eval` even when in check, then initializes `best`
to negative infinity instead of using that score. Except at the maximum-ply
fallback, the computed static score is unused on this path.

Proposed experiment: retain evaluation at the maximum-ply fallback and at
non-check stand-pat nodes; omit it only for remaining in-check nodes. Search
all existing evasions at the same depth and with the same bounds.

Gate: independent patch, exact search fingerprints, unchanged mate/draw/PV
tests, an explicit maximum-ply fallback test, and a count of omitted calls.
Existing counters do not say how many evaluation calls are avoidable. The
compiler might eliminate some work already; source redundancy is not proof
of runtime cost. Measure idle timing before accepting it.

### 3. Precompute Fixed Piece-Square Arithmetic

Location: `src/position.rs`, `evaluate`, currently around line 179.
The evaluator recomputes rank/file/centrality contributions per piece per
evaluation, using fixed formulas. An independent experiment could replace
those formulas with compile-time middle/endgame piece-square tables while
preserving the original material, bishop pair, phase cap, integer division
and side-to-move sign exactly. This is not evaluation tuning or NNUE.

Gate: compare every table entry against the original arithmetic and compare
complete scores across fixtures, seeded legal walks and color flips. Retain
the original formula as a test oracle, not as a production second evaluator.
Then require exact search fingerprints and an idle timing gain. Compiler
optimization/cache behavior may make this less useful than it looks.

### 4. Investigate TT Reuse Without Removing Draw-History Safety

Location: `src/search.rs`, `negamax` and `next_context`.
The TT key includes an order-sensitive reversible-history context and the
halfmove clock. Different reversible move orders reaching the same board can
therefore have different keys. This is deliberate protection against score
reuse with different repetition histories, not an accidental omitted hash.

The 423 hits and zero cutoffs at depth 3 do not prove a TT bug. Most visits
are quiescence, which has no TT probe, and a shallow hit may have insufficient
stored depth to return a score. A genuine hit rate needs probe counts and
depth/entry-bound breakdowns, not total search nodes as its denominator.

Next diagnostic: classify probes, insufficient-depth hits, usable bounds,
history-separated transpositions and replacement collisions at deeper fixed
depth on an idle machine. Consider board-only legal move hints separately
from history-qualified score reuse. Move hints change ordering and possibly
tie choices; this is a different experiment from exact-fingerprint speed work.
Do not simply replace the current TT key with `board.hash()`.

## Lower Priority Until Measured

- Board cloning is not a per-node heap allocation here. The pinned cozy-chess
  `Board` and its `ZobristBoard` contain fixed-size bitboards, rights, counters
  and a hash. Copy/make has a cost, but a make/unmake rewrite adds restoration
  risk and is not justified by the presence of `.clone()` alone.
- PV vectors are assembled per completed iteration/report. The search's PV
  storage and move lists are preallocated/stack-backed, not new heap vectors
  at every visited node. Audit actual allocation sites before rewriting them.
- Fixed-buffer initialization may matter, but source array initialization
  alone does not establish emitted stores. Check generated code and measure
  before introducing unsafe/uninitialized storage.
- More threads, NNUE and aggressive pruning remain separate projects. They
  do not establish whether the current single-thread search wastes work.

## Next Decision

First finish idle timing of cached ordering. Keep or reject it based on real
timing and correctness, then test experiment 1 alone against that baseline.
Keep throughput changes (same nodes, less time) separate from search-policy
changes (different tree). Run the full verification gate for each patch and
use independent timing/paired-opening evidence before promoting anything.
This audit itself changed no engine code or saved executables. Subsequent
requested opt-in implementations are tracked in
[THROUGHPUT-EXPERIMENTS.md](THROUGHPUT-EXPERIMENTS.md); they are not enabled by
default and still require independent timing before promotion.

The later, separately requested search-policy experiment is documented in
[PVS-EXPERIMENT.md](PVS-EXPERIMENT.md). Its node counts need not match; score
and independently verified optimal-root gates replace node equality only in
that dedicated policy comparison, not in the throughput comparison.
