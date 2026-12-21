# Approved-Only History SPRTs

No match started by this task. Both engine options remain OFF by default.
-SirApproved is required before any build or filesystem change.

Single cached x86-64-v3 release build, not PGO, with the release features
coach3-corrhist,coach3-king-safety,coach4-nnue-embed. Both players use the
same binary and embedded current best net. Cache identity includes engine
source tree, compiler, features and net SHA; reuse it across options and clocks.

Read BEST_NET.txt from the worktree pack or G:\coach4\coach4\pack when absent.
Resolve relative net paths beside that file; snapshot/hash the net. Never
promote it. Resolve book/fastchess from existing pack paths, G:\nnue-data or
Downloads; ambiguity requires explicit -Book/-FastChess, no interactive prompt.

Both clocks: Hash16, one native engine thread, concurrency8, paired colour
swaps, OpeningVariety=false, 8moves_v3.pgn. Coach has no UCI Threads setting;
do not send an unsupported option. If advertised by a future build, set1.
8s: 8+0.1, 15000 pairs/30000 games, normalized SPRT0..3, alpha=beta=.05.
60s: 60+0.6, 2000 pairs/4000 games, normalized SPRT-3..1, alpha=beta=.05.
60s requires that option's 8s H1 PASS with the exact same exe/net SHA.

Wait before building and matching for fastchess, cargo/rustc, selfplay/datagen,
trainer, SPSA/tune and gauntlet controllers; print process/PID/command line.
An exclusive shared controller lock prevents two history launchers racing.

Output: coach4\pack\matches\history-<option>-<timestamp>\ in this worktree,
with games.pgn, match.log, config/settings, SUMMARY.txt, RESULTS.txt/JSON.
RESULTS records W/D/L, Elo/error, LLR, pentanomial and verdict. Explicit
fastchess H1/H0 acceptance alone means PASS/REJECT; cap without a decision
means INCONCLUSIVE. Update existing ELO-HISTORY in both worktree/shared pack.
No promotion, merge, tag or release. Each invocation creates a new run.
All played games count toward the cap; no extra two-game smoke/clock match.
Shared run_pack.ps1 changes only by adding optional -MatchDirectory; its
existing defaults and output naming remain unchanged when absent.

## Command Prompt

Fresh worktree/local branch (once):

    cd /d G:\coach4 && git fetch origin && git worktree add -b codex/coach4-history G:\coach4-history origin/codex/coach4-history

Choose ONE at a time, only when approved:

    cd /d G:\coach4-history && coach4\pack\RUN_HISTORY_SPRT_8s.cmd -Option ContinuationHistory -SirApproved
    cd /d G:\coach4-history && coach4\pack\RUN_HISTORY_SPRT_8s.cmd -Option CaptureHistory -SirApproved
    cd /d G:\coach4-history && coach4\pack\RUN_HISTORY_SPRT_8s.cmd -Option Both -SirApproved

For the corresponding 8s H1 winner:

    cd /d G:\coach4-history && coach4\pack\RUN_HISTORY_SPRT_60s.cmd -Option ContinuationHistory -SirApproved
    cd /d G:\coach4-history && coach4\pack\RUN_HISTORY_SPRT_60s.cmd -Option CaptureHistory -SirApproved
    cd /d G:\coach4-history && coach4\pack\RUN_HISTORY_SPRT_60s.cmd -Option Both -SirApproved

Reference: https://github.com/Disservin/fastchess/blob/master/man.md
Normalized SPRT and default pentanomial reporting follow that manual.
Tests execute only argument-builder definitions and synthetic result fixtures:
no fastchess, engine, training or real match.
