# Optional Histories CI Recovery

Read-only baseline: coach4/nnue d37a90f479189b0f6a795d18609256de130cf745.
This is still the current remote NNUE head checked for this task.

The overnight failures were infrastructure/input failures, not a failed history-strength test:

- eff8f87 / run 50717336328: rustfmt module-order drift, plus the missing RC57 STS fixture.
- 387dbdb / run 50717931333: missing coach3/reference-inputs/coach31-sts20.json.
- 21d19ca / run 50718600756: the same missing fixture, on Windows and Linux.
- ee8fb1d fixed the fixture lookup by checking out v3.1.0's fixture at 8be187e301062810d0acd5d743971f54d37ff70b separately. Runs 50720046962 and 50727642743 were subsequently green.

This follow-up validates both frozen inputs before builds, downloads or searches. Regression tests require the separate checkout, reject a missing frozen fixture even when a stale engine-branch copy exists, and ensure preflight cannot build or download an engine/net. The existing full Windows/Linux tests, strict Clippy, search37/RC57 parity and four alternating bench repeats remain intact; no gate was waived.

Busy-gate tests explicitly cover the long-lived run_finetune_matches.ps1 and run_finetune_test.ps1 controllers (including gaps between child jobs), plus coach4-trainer.exe. The launcher waits and prints the blocking processes before builds and before matches. It does not suspend an already-running match if unrelated work is subsequently launched.

No Rust engine source or defaults changed in this follow-up. CaptureHistory and ContinuationHistory remain independent UCI check options, both default false. The current NNUE baseline and option-off engine previously matched 3,592,857 bench nodes; the new CI reruns that comparison on both platforms with search37/RC57 and the pinned published net. Bench timings are diagnostics, not Elo.

For Sir, the shared current best-net pointer is passed explicitly rather than allowing a stale worktree copy to take precedence. A fresh detached history worktree avoids switching or modifying coach4/nnue or codex/coach4-datagen:

    cd /d G:\coach4 && git fetch origin && git worktree add --detach G:\coach4-history origin/codex/coach4-history && cd /d G:\coach4-history && coach4\pack\RUN_HISTORY_SPRT_8s.cmd -Option ContinuationHistory -SirApproved -BestNetFile G:\coach4\coach4\pack\BEST_NET.txt

This command is for Sir to run; it was not executed during this task. It uses 8+0.1, Hash 16, native one thread, concurrency 8, paired openings, normalized SPRT 0..3 (alpha/beta 0.05), cap 30,000 games. No training, matches, merges, tags or releases were started.
