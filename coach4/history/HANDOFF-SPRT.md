# Claude Handoff: History SPRT Launchers, CI Pending

PAUSED: Codex five-hour allowance is 4% remaining (Sir's <5% handoff rule).
No match or training was started. The old continuous goal was already paused.

Work ONLY on codex/coach4-history. Do not merge, tag, release, push main,
coach4/nnue, coach4/dashboard or codex/coach4-datagen. Engine code/options
remain unchanged from ee8fb1d; both histories default OFF.

Task implementation commit: 81f5cd1e4d5fe7143e289845d8bbc1189f1534ec.
Pending Windows/Linux full CI:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50727642743
This handoff-only commit skips redundant CI; source is unchanged from that run.

Implemented:
- RUN_HISTORY_SPRT_8s.cmd / RUN_HISTORY_SPRT_60s.cmd, -Option
  ContinuationHistory|CaptureHistory|Both plus mandatory -SirApproved.
- One cached non-PGO x86-64-v3 release build, exactly release feature set
  corrhist+KS+NNUE-embed. BEST_NET from own pack or shared G:\coach4 pack.
  Snapshot/hash net; verify cached exe/source/compiler identity. Same exe ON/OFF.
- 8+0.1, max30000 games/15000 pairs, concurrency8 Hash16 nativeThreads1,
  normalized SPRT0..3 alpha/beta.05. Existing runner handles random 8moves_v3
  colour-swapped pairs and PGN. No extra two-game clock/smoke games.
- 60+0.6 max4000 games, normalized -3..1, same settings; requires exact
  option/exe/net H1 PASS from8s. No net promotion.
- Process wait extends existing fastchess/spsa/datagen check with cargo/rustc,
  trainer and script gauntlet/tune/selfplay controllers; prints PID/command.
  Exclusive shared controller lock covers preflight/build/matching.
- Exact matches/history-<option>-<timestamp> directory via new OPTIONAL
  run_pack.ps1 -MatchDirectory parameter (only shared-runner default delta).
- RESULTS.txt/JSON W/D/L, Elo/error, LLR, pentanomial/verdict, identities.
  H1/H0 text alone accepts/rejects; cap inconclusive; partial STOPPED.
  Existing elo_history.ps1 -AddRow logs to both own and shared histories.
- No unsupported UCI Threads setting: this engine has no Threads option and
  is natively single-threaded. Send Threads=1 only if a future exe advertises it.

Local native Windows PowerShell5.1 tests passed, with NO builds/matches:
coach4/history/test_history_pack.ps1. Tests inspect plans, actual extracted
Get-MatchArgs definitions (never the runner body), 6 mode/clock combinations,
paired starts, caps, normalization, busy/self exclusion/wait, synthetic
W/D/L/LLR/H1/H0/cap results, exact60s gate, approval refusal and two isolated
ELO-HISTORY appends. CI parses scripts, runs tests on pwsh7 and Windows5.1,
plus existing full Rust release suites/strict Clippy/parity/bench.

Next:
1. Check both jobs of CI50727642743. Do NOT start a real or smoke match.
2. Fix failures only on this branch, rerun CI until green. Current code and
   tests were published; check pack script robustness if needed.
3. Report final head, green CI and full cmd.exe commands from
   coach4/history/SPRT.md. Sir will run approved matches later.

All relevant files:
coach4/pack/history_sprt_helpers.ps1
coach4/pack/run_history_sprt.ps1
coach4/pack/RUN_HISTORY_SPRT_8s.cmd
coach4/pack/RUN_HISTORY_SPRT_60s.cmd
coach4/pack/run_pack.ps1
coach4/history/test_history_pack.ps1
coach4/history/SPRT.md
.github/workflows/coach4-history.yml

Fresh worktree command (new local branch):
cd /d G:\coach4 && git fetch origin && git worktree add -b codex/coach4-history G:\coach4-history origin/codex/coach4-history
If that local branch already exists, use git worktree add with its existing
name instead of -b; do not reset or overwrite another worktree.

Tests need isolated fixture folders only. Local staging copies live under
C:\Users\craig\OneDrive\Desktop\Coach Current\analysis-runs\history-pack-staging.
No source files in G:\coach4 were edited or updated by Codex.
