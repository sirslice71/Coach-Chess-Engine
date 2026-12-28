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
2024. Both mixed recipes collect new rows, then use all eligible COMPLETE V2
raw400 pools under dataRoot/selfplay-relabel. The second sets WDL to zero for
self-play rows only. Control and scratch6 skip self-play, checking and labelling.
Scratch training mixes January through June, width 2048, 640 superbatches.

At training start the journal freezes the ordered paths, dataset IDs, row counts
and SHA-256 of the positions files. Restore changed files before resuming. New
pools wait for the next mixed cycle. The requested 3% is capped at
maxPassesPerRow (default 8) times poolRows divided by (100,007,936 times
superbatches), rounded down to whole parts per million. Below 1 ppm training
stops. The dry run shows pending values until the list is frozen. Status reports
actualShare as a fraction, poolRows, passesPerRow and skippedStages. The match
note in ELO-HISTORY includes the effective share.
The release reference is pinned to the 4.0.1 net by filename and SHA-256.
After a release, finish the current cycle and exit before editing releaseNet
and releaseSha256 together in loop-config.json. Use the published net file
and its full lowercase SHA-256. The next launch reads both settings. Changing
the config mid-cycle would invalidate its journal signature. Each measurement
retains its own releaseSha256 while status reports the configured reference.

The supervisor waits for the shared history lock and three minutes of idle
time before a cycle or retry. It checks again between stages. Datagen records
Stockfish 19 labels at 50,000 nodes during play. The checker validates that
dataset before offline V2 relabelling excludes mates and rows above 400
absolute raw cp. The nightly script trains only. The existing 8+0.1 net pack
runs one normalized SPRT. H1 promotes immediately. H0 or a cap LLR below
1 ends the test. Only an undecided 4,000 games at LLR >= 1 gets another
4,000 games with SPRT disabled, a distinct seed and the same equipment.
The loop pools the saved pair counts and promotes at combined LLR >= 1.
Each match has a separate history ID. The journal records the seeds,
file hashes and decision before updating BEST_NET. Status includes
matchNumber and lastResults.combined. Already committed legacy promotions
are retained. No config migration is needed.
A promoted net gets a separate fixed-length measurement against the release.
A measured gain >= 30 Elo prints `RELEASE DUE`. No release action follows.
Results go to `G:\coach4\coach4\pack\history\ELO-HISTORY.txt` and its CSV.

## Switching to confirmation

Run the following command from Command Prompt with the separate development
checkout still present. It uses the local rotation file already in the live
checkout. It refuses to replace that file or an existing STOP_LOOP marker.

    python -B G:\coach4-confirm-rule\coach4\loop\switch_confirm.py

The helper requests STOP_LOOP immediately and waits for the stage to end
and the loop lock to be released. It checks the journal and configuration,
switches to the remote confirmation tip detached and restarts continuously.
It leaves any operator stop in place and refuses a twice-failed stage.

## UCI preflight

The pack calls uci_probe.py through uci_probe.ps1. Keep both beside the pack
scripts. The existing Python interpreter sends ASCII teacher commands over
redirected pipes. The Coach probe encodes EvalFile paths in UTF-8 without a
preamble. All probes have a 15-second timeout. Pool paths use base64-encoded
UTF-8 so no console code page needs changing.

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
