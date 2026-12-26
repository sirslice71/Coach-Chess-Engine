# Coach unattended loop

Use Command Prompt on Sir's Windows PC. The launcher uses Windows PowerShell
5.1, Python 3.10+ and the existing Coach toolchain. PowerShell 7 can also run
`run_loop.ps1`. Keep the loop checkout separate from the shared best-net checkout.

```cmd
G:\coach4-loop\coach4\loop\RUN_LOOP.cmd
G:\coach4-loop\coach4\loop\RUN_LOOP.cmd -SirApproved -Once
G:\coach4-loop\coach4\loop\RUN_LOOP.cmd -SirApproved
```

The first line previews the plan without writing files or launching workers.
The second completes one cycle, including any unfinished cycle. The third
repeats until stopped. Approved runs can change the shared BEST_NET.txt.

## Settings and sequence

Edit `loop-config.json` between cycles. Defaults are one million unique positions
per cycle, 18 workers, a 20 GiB free-space floor and the four recipes in file
order. Fine-tunes start at the best checkpoint and use January and February
2024. The two 3% recipes use the current cycle's verified V2 rows. The second
sets WDL to zero for those rows only. The control omits self-play training
rows. Scratch training mixes January through June, width 2048, 640 superbatches.
The release reference is pinned to the 4.0.1 net by filename and SHA-256.
Update both fields when the reference changes.

The supervisor waits for the shared history lock and three minutes of idle
time before a cycle or retry. It checks again between stages. Datagen records
Stockfish 19 labels at 50,000 nodes during play. The checker validates that
dataset before offline V2 relabelling excludes mates and rows above 400
absolute raw cp. The nightly script trains only. The existing 8+0.1 net pack
handles SPRT and promotion, including LLR >= 1 at the 4,000-game cap.
A promoted net gets a separate fixed-length measurement against the release.
A measured gain >= 30 Elo prints `RELEASE DUE`. No release action follows.
Results go to `G:\coach4\coach4\pack\history\ELO-HISTORY.txt` and its CSV.

## Stop and resume

Create `G:\nnue-data\coach4-loop\STOP_LOOP` to finish the active stage and
stop. Remove the marker before restarting. Dashboard readers can read
`G:\nnue-data\coach4-loop\loop-status.json` at stage transitions and every
30 seconds during worker execution. It includes cycle, stage, phase, progress,
bestNet, lastResults, freeGB, errors and updatedUtc.

After a power loss rerun the same approved command. Keep the config and
checkout unchanged while resuming. The loop reads the newest valid state
copy, checks the datagen journal, and resumes training from the highest
sealed checkpoint with verified hashes, including Adam state. Data shuffling
is stochastic. Resumption does not promise identical subsequent minibatches.
Fastchess resumes from a compatible config.json. A finished summary can
replay the history and promotion steps without another match. Damaged files
or interrupted output folders are retained with an `.aside-` suffix.
If both state copies are lost, restore a known good journal before restarting.

After two failures at one stage, correct the printed error and add
`-RetryFailed` to the approved command to reset that stage's failure count.
A low-space stop requires freeing space before restarting. No automatic
checkpoint or match cleanup runs.
