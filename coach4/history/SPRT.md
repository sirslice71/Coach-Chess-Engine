# Approved-Only History SPRTs

No match started by this task. Both engine options remain OFF by default.
-SirApproved is required before any build or filesystem change.

Single cached x86-64-v3 release build, not PGO, with the release features
coach3-corrhist,coach3-king-safety,coach4-nnue-embed. Both players use the
same binary and embedded current best net. Cache identity includes engine
source tree, compiler, features and net SHA; reuse it across options and clocks.

Read BEST_NET.txt from the worktree pack or G:\coach4\coach4\pack when absent.
Resolve relative net paths beside that file; snapshot/hash the net. Re-read it
at match start after the final idle wait; if its SHA changed after preparation,
prepare/reuse a binary for the newly promoted net and gate again. Print the
actual match net path and SHA. Never promote it. Resolve book/fastchess from existing pack paths, G:\nnue-data or
Downloads; ambiguity requires explicit -Book/-FastChess, no interactive prompt.

Both clocks: Hash16, one native engine thread, concurrency8, paired colour
swaps, OpeningVariety=false, 8moves_v3.pgn. Coach has no UCI Threads setting;
do not send an unsupported option. If advertised by a future build, set1.
8s: 8+0.1, 15000 pairs/30000 games, normalized SPRT0..3, alpha=beta=.05.
60s: 60+0.6, 2000 pairs/4000 games, normalized SPRT-3..1, alpha=beta=.05.
60s requires that option's 8s H1 PASS with the exact same exe/net SHA.

Require 180 uninterrupted idle seconds independently before preparation/build
and before playing. Poll every 5 seconds; any busy observation resets the
idle timer. Use a monotonic clock. Print blockers (process/PID/command line)
or idle countdown once every 60 seconds, including when waiting on the
exclusive history-controller lock.

Busy names: fastchess, cargo, rustc, coach4-trainer, coach4-datagen,
coach4-spsa, loss_miner (plus legacy selfplay/gauntlet/tune executables).
For any process, also match command lines containing
run_(clocklead_gauntlet|pack|nnue_pack|net_vs_net|calibration|tune_check|search_tune|loss_mining).ps1,
overnight.ps1, verify.py, make_release.py, build_pgo.py, training_totals.py,
RELABEL_FINETUNE_LATEST, run_datagen.ps1 or run_finetune_test/matches.ps1.
Exclude this controller's own PID. This gates the start; it does not suspend
an already-running match if unrelated work starts later.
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

Ready-to-run continuation test, creating or updating only the history worktree:

    cd /d G:\coach4 && git fetch origin && (if not exist G:\coach4-history\.git git worktree add --detach G:\coach4-history origin/codex/coach4-history) && cd /d G:\coach4-history && git switch --detach origin/codex/coach4-history && coach4\pack\RUN_HISTORY_SPRT_8s.cmd -Option ContinuationHistory -SirApproved -BestNetFile G:\coach4\coach4\pack\BEST_NET.txt

The command queues rather than starting builds/games while any listed work
is active. It was not executed during development. Synthetic tests advance
a fake monotonic clock and switch a temporary BEST_NET pointer while queued;
no real engine preparation or match is invoked by those tests.
