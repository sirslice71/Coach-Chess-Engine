# Dashboard progress

Every training input mode writes `<out>/<id>.progress.json` before training and after each completed optimizer superbatch. Bullet's actual completion event supplies the average loss and elapsed seconds; queued or prefetched batches never advance the counter. Console observer, loss logging, checkpoint format and save cadence are unchanged.

The seven fields are `id`, `superbatch` (completed), `superbatches` (schedule total), `started_utc`, `updated_utc` (UTC ISO 8601), `seconds_last_superbatch` and `loss`. Startup has zero seconds and null loss. Non-finite loss is represented as null.

A fresh schedule (including `--init-from`) starts at 0. With `--start N` the initial completed counter is N-1. On `--resume`, an existing matching progress file retains its original start timestamp, but the counter is reset to N-1 rather than trusting a possibly newer progress file. Legacy checkpoints without progress start a new timestamp. Fine-tunes use the new id and schedule total, not their source checkpoint's count.

Each update writes and syncs `<id>.progress.json.tmp`, closes it, then atomically replaces the destination. Windows uses MoveFileExW with REPLACE_EXISTING and WRITE_THROUGH; Unix uses rename. Transient Windows access/sharing/lock conflicts are retried for up to one second, without removing the old file. A failed write leaves the previous progress intact and reports an error. Only one trainer may own a given output id.

The pinned Bullet high-level wrapper does not expose its completion observer. `src/training.rs` adapts that wrapper through Bullet's public `train_with_observer`, retaining its scalar Chess768 mapper, default entry weights, console observer and checkpoint callbacks. The save format is shared with network construction. Keep this adapter aligned if Bullet or the network's target/weight configuration changes; its upstream MIT notice is in `BULLET-ADAPTER-LICENSE`.

CPU unit tests simulate events and file updates only. They do not start training. HOLD TRAINING remains in effect.
