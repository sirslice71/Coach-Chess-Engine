# Three-pool comparison

Keep the rotation loop stopped. Run from cmd.exe and repeat the same command after a crash.

    powershell.exe -NoProfile -ExecutionPolicy Bypass -File G:\coach4-lc0-train\coach4\loop\run_trial.ps1 -WaitForLabels -SirApproved

The writer publishes each finished directory by rename. Waiting for publication
does not hold the shared lock. Missing COMPLETE in a published directory, a
changed teacher, changed row, duplicate dataset, wrong map or changed baseline
stops the trial. Without -WaitForLabels, even an absent directory stops it.
The trial cannot produce labels. Use run_trial.ps1 only, never pass trial.json
to run_loop.ps1.

After acquiring the shared history lock and three idle minutes, the supervisor
freezes the full SHA of the selected 6fd73776 net and verifies its original sealed
checkpoint. It checks January and February binpacks, the opening book and
fastchess by SHA. Both executables build in the new worktree. Keep that checkout
unchanged until the trial finishes.

Only cycles 16, 17 and 19 contribute self-play rows. The three arms share seed
20261223, LR 0.00001, eight superbatches and the same integer-ppm share up to
3% and eight passes. Only lc0-score zeros the game-result contribution on
self-play rows. The trial reader orders parallel Leela conversions and seeds
its shuffle. Recovering a checkpoint replays the input stream up to its row
offset without retraining those batches. This can take time. CUDA arithmetic
is not guaranteed bit-identical.

Match folders use loop-161719 plus the recipe name. Each screen uses 8+0.1,
srand 323439, 2000 pairs and normalized SPRT. Only undecided screens at
4000 games with LLR >= 1 get 4000 fixed games with srand 323440. H1 or
combined LLR >= 1 qualifies. After all matches are logged, highest unrounded
Elo among qualifiers wins, then higher LLR, then recipe order. Both figures
use pooled pentanomial counts for confirmed candidates.

State, backup, trial-status.json and temporary staging are under
G:\nnue-data\coach4-lc0-train. STOP_TRIAL there pauses at a stage boundary.
Remove only that stop request before resuming. A completed trial cannot be
started again by repeating the command.

## Cycle 20 handoff

Leave the rotation stopped until the trial is done. Preview from cmd.exe.

    python -B G:\coach4-trial-handoff\coach4\loop\handoff.py

Apply and run the original nonstop rotation.

    python -B G:\coach4-trial-handoff\coach4\loop\handoff.py --apply

The preview uses existing locks and creates no files. The script checks both
trial journals, the selected best, both rotation journals and the rotation3
config. Only blank stop markers are accepted as the operator's pause.
An unchanged best resumes the run. A promotion archives the interrupted run
including STOP, its PGN sidecars and byte copies of the journals, then asks
the original controller to initialize cycle 20 with the promoted best.
The archive and restart markers live in G:\nnue-data\coach4-trial-handoff\cycle-20.

Repeat the apply command after an interruption during handoff. Once the
rotation has advanced, use the normal rotation launcher for future restarts.
