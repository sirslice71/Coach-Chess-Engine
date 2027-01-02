# Coach live dashboard

One page, `dashboard.html`, that shows Coach as it stands on Sir's PC and
refreshes automatically. Run this branch in Command Prompt with

    G:\coach4-dashboard-lc0\coach4\dashboard\START_DASHBOARD.cmd G:\coach4

The Leela panels refresh with data.js every 15 seconds. The browser checks
for changes every five seconds. No page reload is needed.

- Labels follow cycles 19, 17 and 16. The pending manifest supplies the
  block size and total. Directory entries supply offsets and timestamps.
  The rate counts rows committed in the trailing ten minutes, including
  the previous pool. During startup the first block anchors the elapsed
  time. ETA covers all remaining rows using matching V2 totals for queued
  pools. After five minutes without progress the ETA becomes stalled.
- The three-net trial combines completed journal records with live training
  and fastchess progress. Qualified means eligible for selection. Only
  the completed journal identifies the winner.
- The speed table appears only when lc0-speed.json exists. Clear is the
  paired V2 decision reported by the speed check.

The updater and server reject output under G:\nnue-data. Self-play controls
are disabled for that data tree. The button instructions below apply only
to separate writable test data. The dashboard checks its own lc0 branch
for code updates and continues to read AI status from coach4/dashboard.

The **Self-improvement loop** panel reads only
`G:\nnue-data\coach4-loop\loop-status.json`. Set `COACH_LOOP_STATUS` before
launching or pass `-LoopStatus` to the updater to override the file. Reads
allow concurrent writes and atomic replacement. Missing or damaged updates
retain the last valid snapshot until the updater exits. A running stage turns
stale after five minutes. RELEASE DUE uses the last release check at or above
30 Elo against the current release net. Older snapshots without both hashes
use Elo alone. Dashboard controls never start or stop this loop.

Other panels include

- **Best net**: what `BEST_NET.txt` points at, where it came from, when it became best.
- **Suggested Elo**: the latest calibration (CCRL Blitz) plus the Elo of every
  change kept since. Gains measured against Coach itself usually shrink against
  other engines, so anything above the measured number is an estimate until
  the next calibration.
- **Right now on the PC**: running matches, the search tune, training, and the
  fastchess, Coach, trainer and tuner programs that are open.
- **Development activity**: generate data, train nets, net vs best, promote, search
  tune, tune check, calibrate. The stage lights up from what is running; when
  nothing is, it comes from `ai-status.json`.
- **Matches running**: games played of the total, score, W/L/D, Elo, LOS and the
  SPRT's LLR, read from the end of fastchess's `match.log`.
- **Search tune and training**: round of rounds, games, settings moved;
  superbatch of superbatches and the overnight queue.
- **What each AI is working on** and **next best steps**: from `ai-status.json`.
- **Elo over time**: the rating line (measured points and estimates) and every
  test's Elo against its own baseline, coloured by kept, dropped or undecided.
- **History**: every row of `coach4\pack\history\ELO-HISTORY.csv` (the Elo
  history log that the pack scripts append to), and the 30 newest matches.

## How it stays live without a server

`update_dashboard.ps1` reads Coach's files and writes `data.js` next to the
page on a 15-second timer. The page rereads `data.js` every five seconds. Browsers allow a page opened
from a file to load a script next to it, so no web server is needed.

The updater only reads. It never starts, stops or changes a match, tune,
calibration or training run, and never pulls or switches branches. It runs at
Idle priority, reads only the last 80 lines of a match log, rereads a file only
when it changed, and reads git (branch and last commit) every cycle.
Only one updater runs at a time. After a pull, the updater restarts itself
with its new code and the open page reloads itself, so nothing needs closing.
On a branch without the Elo history log (such as `coach4/search-tune`), the
history comes from the dashboard's own copy of `elo-history-seed.csv`.

## Self-play buttons

The **Self-play data** card shows Codex's self-play generator: the open or
newest run in `G:\nnue-data\selfplay\run-*`, positions, games, positions per
hour, repeats skipped, and time left. It reads the run's own `checkpoint.json`,
so it shows runs started from a Command Prompt too.

Start and Stop work when the page is opened at http://127.0.0.1:8765/, which
`START_DASHBOARD.cmd` does. A small helper, `control_server.ps1`, serves the
page there. It listens on 127.0.0.1 only (this PC), and a press must carry the
random key it put in the page, so no other web page can press the buttons. It
can only start and stop self-play.

- **Start** runs `G:\coach4-datagen\coach4\pack\run_datagen.ps1` (Codex's
  launcher) with the best net from `G:\coach4\coach4\pack\BEST_NET.txt`, a
  minutes or positions limit, as a new run or resuming the latest, in a
  minimized window titled "Coach self-play". Its log is in `selfplay-logs\`.
- **Busy check:** Start is refused while fastchess (a match), a Coach engine,
  the search tuner, net training or a Rust build is running, and the card says
  which. "Start anyway" asks you to confirm first.
- **Stop** applies only to the dashboard launcher identified by process ID and start time. It writes `STOP` in the open run folder and sends Ctrl+C to the "Coach
  self-play" window, as if pressed there: the generator finishes the games in
  progress and marks the run COMPLETE. Nothing is killed.
- A red banner shows whenever self-play runs at the same time as a match, the
  search tune or net training.

## Net training

The training card shows every running `coach4-trainer train`, wherever its
`--out` folder is, from its command line. The superbatch is exact when the
trainer writes `<out>\<id>.progress.json` after each superbatch (or its output
goes to a `.log` file in that folder); otherwise it is an estimate from the
checkpoint times, marked "about". A progress file not updated for more than 3
times the last superbatch's time shows the run as stalled.


## PC health

The PC health card shows CPU use (and how many threads are at 90% or more),
GPU use, temperature, memory and power from `nvidia-smi`, system memory, free
space on C: and G:, and which programs use the CPU (Coach's own work listed
first). It turns amber or red, with a red bar on top, when the CPU or GPU has
stayed at 95% or more for the last 3 readings (about 45 seconds), the GPU
reaches 83 C, memory passes 93%, or a drive has under 5 GB free. Windows gives
the CPU cores' own temperature only to programs run as administrator or to
tools like LibreHardwareMonitor, so the card shows the board's ACPI thermal
zone where Windows offers it, and "not available" with that reason otherwise.
It reads once per updater cycle (30 s) and installs nothing.


## Update button

Every 15 seconds the updater fetches `origin coach4/dashboard` (a fetch changes
no files) and the page shows a blue bar when a newer dashboard is there, with
what changed. **Update dashboard** (on http://127.0.0.1:8765) fetches that
branch only, checks its newest commit out (detached) in the dashboard's own
folder, restarts the updater and the control helper, and reloads the page.
It refuses while a self-play Stop is still finishing its games, if the folder
is on another branch or has local changes, and shows git's message if git
fails. `test/update_test.ps1` checks all of this in CI on Windows and Linux.

## Start it on Sir's PC

The dashboard lives on branch `coach4/dashboard`. Give it its own worktree so
the worktree that runs matches (`G:\coach4`) is never switched. In Command
Prompt (cmd.exe):

```bat
cd /d G:\coach4 && git fetch origin coach4/dashboard && git worktree add G:\coach4-dashboard origin/coach4/dashboard && G:\coach4-dashboard\coach4\dashboard\START_DASHBOARD.cmd G:\coach4
```

Later, just double-click `G:\coach4-dashboard\coach4\dashboard\START_DASHBOARD.cmd`
(it reads `G:\coach4` by default). To start the updater at every sign-in:
`SCHEDULE_DASHBOARD.cmd` (and `SCHEDULE_DASHBOARD.cmd remove` to undo).

To start the updater at every sign-in (Command Prompt):

```bat
G:\coach4-dashboard\coach4\dashboard\SCHEDULE_DASHBOARD.cmd G:\coach4
```

To get a newer dashboard later (this changes only the dashboard's own folder):

```bat
cd /d G:\coach4-dashboard && git pull --ff-only origin coach4/dashboard
```

## Keeping "what each AI is working on" current

`ai-status.json` on branch `coach4/dashboard` is the source. Every 15 seconds
the updater runs `git fetch origin coach4/dashboard` in the dashboard's
worktree and reads the file from that branch, so a change shows on the PC
on the next refresh with no pull. A fetch changes no files.

Any session updates it by editing the file on `coach4/dashboard` and pushing:
set `updated` (UTC, ISO 8601) and `updated_by`, then change the AI's `doing`,
`branch`, `state` (working, waiting, parked, idle or done) and `next`, the
`loop_stage` (one of the stage names above), `loop_note`, or `next_steps`.
Write it in plain English; it is shown as text, never as HTML.

## Tests

`test/control_test.ps1` checks the buttons on Windows with a stand-in
generator: a press without the key is refused, Start is refused while a
stand-in fastchess runs, Start runs the generator, and Stop's Ctrl+C makes it
drain and mark the run COMPLETE.

`test/make_sample.py` builds a folder laid out like `G:\coach4` with a best
net, the Elo history log, a running tune check, a finished clock-lead pack, a
calibration, a half-done search tune and a training log. CI runs the updater
against it with Windows PowerShell 5.1 and PowerShell 7, checks that no sample
file changed, and renders the page in jsdom with `test/render_check.cjs`.
