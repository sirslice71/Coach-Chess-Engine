# Datagen Handoff: Run Gate And Dashboard Controls

Only codex/coach4-datagen. Verified code 421c87ccd3482a9a8aeefc48cb28f50a87ea3721.
CI 50578910603 green Windows/Linux: 217 default / 249 datagen tests each,
zero failed/ignored; strict Clippy/format, lifecycle/SF19/PGN/validator all pass.
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50578910603

Read coach4/results/datagen-run-gate-20261219/REPORT.md for details and full
cmd.exe commands. Current implementation: identical console/RUN-SUMMARY.txt
block; handled failure summaries use committed counts and INCOMPLETE; preflight
refusals never modify completed data. Abrupt kill/disk failure cannot guarantee
cleanup/summary. CHECK_DATAGEN_RUN.cmd positional folder or -Latest streams
checks of markers, checkpoint/stats rows, line format/weights, hashes and shared
PGN inclusion. Exit 0 PASS, nonzero first FAIL; no repair or writes.
Progress every 60 seconds even without a finished game; ETA to dispatch limit,
not end of drain. STOP in active folder drains, marks COMPLETE, removes STOP,
prints Stop reason: stop-file. ACTIVE_RUN.txt beside run folders exists from
DATAGEN_READY to handled exit; OS lock prevents competing pointer owners.
Stale pointer after abrupt kill is replaced by next locked run.

Muse36 fixes remain: sibling-first BEST_NET, startup hashes, weighting ON at
200 cp with -NoWeight, saved resume policy, unambiguous SF19 cache selection,
trainer requires COMPLETE/no INCOMPLETE for every input, CMD resume/book helpers.
Data G:\nnue-data; worktree G:\coach4-datagen; BEST_NET from G:\coach4.
Sir's first real generation is running the older build: DO NOT disturb it.
Update/relaunch only after that run exits; no hot upgrades.
No engine search/eval changes, no merge/tag/release or coach4/* branch pushes.
This task is complete; wait for Sir's next task. Preserve the account low-usage
pause rule (below 5% remaining means prepare handoff, no new work).
