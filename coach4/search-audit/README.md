# Coach 4 search audit

Base: `878c44b6622a3f80d613e663a85ae867334aa40c` (coach4/nnue).
All eight added UCI check options default **false**. No NNUE, clock, training,
release, or tuning changes. No matches have been started by this task.

## Frozen-base audit

Paths below are relative to the repository, line numbers refer to the base.
`S` = coach3/src/coach2_search/search.rs; `P` = same directory/pos.rs;
`N` = coach3/src/nnue.rs.

| Item | Status and evidence |
|---|---|
| a. Qsearch TT | Present: S:1847, probe 1869, store 1898. Contextual q-ply/halfmove key; guarded for repetition and low material. |
| b. Qsearch check evasions | Present: S:1924 legal evasions; 1929 mate; no stand-pat in check at 1905. Existing caveat: q-ply cap 16 returns static eval even in check at 1935. Left unchanged. |
| c. Improving LMR | Missing: S:1633-1666 has no improving flag. |
| d. Improving margins | Missing: S:1471-1483 RFP and 1601-1615 quiet futility/LMP margins are fixed. |
| e. IIR | Missing: S:1411-1796. |
| f. ProbCut | Missing: S:1411-1796. |
| g. Multi-cut | Missing: S:1411-1796; existing null move is not multi-cut. |
| h. PV reductions | Present/suspected by the requested audit policy: S:1633-1666 permits PV LMR after move index 5; reduction helper S:93-96 subtracts one, not necessarily to zero. Null move S:1504 requires a null window; base has no IIR. |
| i. Late quiet cuts | Partial/suspected: S:51-54,1601-1615 LMP only at depth 1 after 7 **total** move entries, not 7 searched quiets. Depths 2 and 3 have no LMP. Separate quiet SEE pruning S:1811-1844 can cut at depth 2 after one total move, before 8 quiets. |
| j. NNUE accumulator | Eager incremental, not lazy: P:665-668 calls nnue_make during every legal make; P:740-776 builds feature deltas; N:396-425 applies both perspectives immediately. Null moves copy the frame (P:683-698,N:428). Forward P:731-734 reads the current frame. Debug builds additionally refresh/assert (P:779). |
| k. NNUE SIMD | No explicit AVX2 intrinsics or runtime AVX dispatch. N:246-277 contains i16 fused updates; N:328-338 contains paired i16 forward products. CI disassembles the actual post-ThinLTO x86-64-v3 executable (including outlined dot-product helpers), recording exact vector/YMM opcodes in nnue-assembly.json/.txt. A source comment or pre-LTO wrapper is not proof of SIMD; generic builds need not emit AVX2. NNUE source unchanged. |

These suspected cuts are hypotheses, not demonstrated strength bugs. In particular,
quiet SEE pruning is not the same algorithm as late move count pruning.

## Experimental constants (not tuned)

| UCI option | Initial rule |
|---|---|
| ImprovingLMR | Same-side corrected static eval strictly exceeds two-ply ancestor; subtract 1 from LMR, floor zero. Check/null gaps and mate-band values are not trend samples. |
| ImprovingLMRBoth | Non-PV only: subtract 1 when improving, add 1 otherwise; reduction floor zero, reduced child depth at least 1. Takes precedence over ImprovingLMR at non-PV nodes if both are enabled; the original option otherwise stays unchanged. |
| ImprovingMargins | Improving RFP margin 250 instead of 300 cp; quiet futility margin 250 instead of 200 cp. Existing depth restrictions retained. |
| IIR | Null-window, non-root, no TT move, depth >=6: reduce local depth by 1 and store only that actual depth. |
| ProbCut | Depth >=6, beta+150 cp, first 8 non-losing captures; qsearch confirmation then depth-4 child search. Require finite non-mate fail-high. |
| MultiCut | Depth >=7, first 6 ordered moves at depth-4, require 3 finite non-mate fail-highs. |
| PVReductionGuard | Prohibit LMR at wide-window PV nodes. Also blocks IIR/null-move/speculative probes if an entry PV window was narrowed to a null window by a TT bound. |
| QuietPruningGuard | Before quiet non-promotion SEE or existing LMP cuts, require 8 fully searched nonchecking quiets at depths 1-2, 12 at depth 3. Captures unaffected; no new depth-2/3 LMP added. |

IIR/ProbCut/multi-cut additionally exclude checks, repetition, singular exclusion,
null/probe nesting, low non-pawn material and promotion-ready pawns. Probes
restore trend/exclusion state; interrupted search uses the existing root recovery.
ProbCut/multi-cut never install a full-depth parent TT bound.
Both probes run after null-move pruning and before the move picker, with their
existing guards unchanged. Probe ordering uses the node's TT move and the ply's
killers. A capture TT move must pass the same non-negative SEE test (computed
explicitly when TT priority bypasses ordinary capture scoring). Checking moves
and promotions consume no slots: the limits are 8/6 actually searched moves.
Changing an option clears evaluation-dependent search caches; an unchanged false
setting is a no-op. Options survive position reset, ucinewgame and Hash changes.

## Evidence

CI runs full unfiltered tests plus strict Clippy in default, NNUE, plain search
and NNUE-only configurations on Windows/Linux. Frozen base comparisons include
37 search rows, RC57 (37+20 STS), 815 clock rows, 280 virtual-clock rows and
327 UCI commands. Both HCE fallback and the frozen published net are checked.
Only the eight added option advertisement lines are removed from UCI comparison.
Bench: first 10 frozen positions at depth 10, four alternating repeats.
Results, full output and compiler assembly are uploaded as CI artifacts.
Option-on position diagnostics validate legal bestmoves/PVs; they are not games.
The depth-11 diagnostic runs each of the eight options alone and all-off over
all 37 frozen search jobs with the v4.0.0 release net, Hash 16 and one thread.
It records per-row nodes, scores, PVs and completed depths in depth11.json;
normal mate/plateau stop rules remain in force. verify.py also pins the all-off
bench total to 3,592,857 rather than merely comparing it with the base.

## Approved-only SPRT launcher

`RUN_SEARCH_OPTION_SPRT.cmd -Option ProbCut -SirApproved` tests exactly one
of the table's options ON against all eight OFF, same embedded best net and exe.
It refuses before any build or match without approval. The best-net pointer is
G:\coach4\coach4\pack\BEST_NET.txt, read after queueing and again at match start,
with SHA-256 printed. Build settings: release, x86-64-v3, release features
coach3-corrhist,coach3-king-safety,coach4-nnue-embed; not PGO.

The approved history idle policy is reused: no fastchess, cargo, rustc, trainer,
datagen, SPSA, loss miner, or night-line controller, self-play/fine-tune/net-vs-net.
Require 180 uninterrupted idle seconds before build and a fresh 180 before each
match; report blocking commands once per minute. Shared history/search lock avoids
two queued controllers racing. If a net changes during waiting it is reselected;
if it changes between fast qualification and slow stage the run refuses rather
than applying an old qualification to a new net.

- Fast: 8+0.1, normalized SPRT 0..3, alpha=beta=0.05, max 30,000 games.
- Then only on H1 PASS or cap INCONCLUSIVE with LLR >=0:
  60+0.6, normalized not-worse SPRT -3..1, max 4,000 games.
- Both: Hash 16, native Threads 1, concurrency 8, 8moves_v3 random opening pairs,
  both colours, OpeningVariety off. No promotions or defaults changed.
- PGN, logs, RESULTS.txt/json under pack/matches/search-option-OPTION-TIMESTAMP;
  existing pack summary and Elo history retained.

Command Prompt, from anywhere (do not run until approved):

```bat
cd /d G:\coach4 && git fetch origin && (if not exist G:\coach4-search-audit\.git git worktree add --detach G:\coach4-search-audit origin/codex/coach4-search-audit) && cd /d G:\coach4-search-audit && git switch --detach origin/codex/coach4-search-audit && coach4\pack\RUN_SEARCH_OPTION_SPRT.cmd -Option ProbCut -SirApproved
```

