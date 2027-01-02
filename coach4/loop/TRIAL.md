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

The trial never edits the rotation journal or restarts it. If the incumbent
stays, resume the original rotation with its original config after clearing
its intentional STOP_LOOP. If the incumbent changes, leave the loop stopped.
The old self-play snapshot and its journal both require 6fd73776.

To keep the new best, restart cycle 20 from scratch. With both locks held
and the rotation stopped, verify the saved cycle is 20 at selfplay and its
config digest matches loop-config-rotation3.json. Archive both loop-state
JSON files, loop-status.json and the matching run-loop-000020-RECIPE folder
and its adjacent .pgn, .pgn.pending.json and .pgn.state.json files if present
outside the active data directories. RECIPE is the journal recipe name.
Keep a backup of the old net. Leave the journal pair in place until replaced.
Use the original controller with that config to load the journal and call
Loop.new_cycle(20) on the loaded instance after moving the run files aside.
It reads the new BEST_NET and writes both checksummed journals. Verify both
before releasing the locks and resuming rotation. Removing both journals
alone would start cycle 1. Editing a saved hash would mix two generators.
