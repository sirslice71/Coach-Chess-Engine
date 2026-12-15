# Quiet-Move History Experiment

Status: **correctness verified; promising timing and two positive smoke results;
broader-opening acceptance pending**. Source/test preparation was held during the user's CMD
timing tests; verification ran after the user confirmed the window was free.
The feature remains disabled by default. Saved control executables remain
untouched. The completed first smoke match is recorded below.

## Scope and Isolation

Feature: `quiet-history`, disabled by default and independent of `pvs` and
`throughput-experiments`. Existing saved control/candidate executables are not
rebuilt or overwritten. No version bump, commit, push, release, Coach 2.0 edit
or Muse edit is included.

This is a search-ordering heuristic, not permanent learning or a change to
evaluation. It does not change search depth, legal moves, draw policy, time
management or TT score/history qualification. Repetition history and learned
quiet-move history are different data and remain separate.

## Implementation

- A per-searcher 16 KiB table indexes side/from/to and stores signed i16
  scores bounded to +/-4096. There is no global mutable state or per-node
  allocation for the table. It is compiled out of ordinary non-feature builds.
- Each new search clears the table; iterative-deepening iterations within
  that search share it. Clear Hash/new-game clearing also resets it. No
  statistics carry across separate `go` commands in this first experiment.
- History is a secondary tie break within the original quiet-move priority.
  The original TT/capture/promotion primary key is untouched, including its
  existing king-capture ranking. Normal coordinate tie breaks remain last.
- Only a completed quiet-move beta cutoff earns a reward. Its previously
  searched quiet siblings receive penalties. Captures, promotions, unsearched
  moves and root-filter exclusions are not updated. Quiescence neither sorts
  by nor learns quiet history; TT shortcut returns do not teach it either.
- The initial depth bonus is `min(depth,16)^2`; bounded gravity updates reduce
  saturation and allow evidence to change direction. These are untuned
  experimental constants, not imported engine parameters or claimed optima.
- A cutoff already completed in a descendant may update statistics during an
  iteration that later aborts. The aborted move itself earns no update, no
  partial root result is published, and the next search starts from zero.
- Existing cached and reference sorting backends are preserved; history uses
  its own experimental key extension so default ordering remains separate.
  Profile TSVs append reward/penalty counts; normal builds compile increments
  out. Default/PVS selection and history selection are compile-time switches.

## Regression Coverage

Two table unit tests cover bounded/reversible-direction updates, extreme
input bonuses, side/from/to independence and complete reset. Five search unit
tests cover zero-history order equivalence, preserved TT/tactical priority,
quiet preference, searched-prefix penalties, root exclusions, ignored capture/
promotion updates, reset/interruption behavior and quiescence isolation.

The score oracle compares explicit history-on/off implementations in both
full-window and PVS modes. It covers the 20 fixtures at depths 2/3 and the
English/Ruy Lopez cases at depth 4. Every selected root move must reproduce
the reference score when forced through ordinary no-history alpha-beta.
Existing mate-in-two, forced-loss, rule50/repetition, UCI lifecycle and other
regressions also apply. Executed results are distinguished below from pending
strength/release acceptance.

## Verification Once CMD Timing Finishes

From the Coach 3.0 folder in PowerShell, only after the machine is available:

```powershell
.\scripts\verify-quiet-history.ps1 -IdleConfirmed
```

Without `-IdleConfirmed`, the script throws before creating output directories
or invoking any Rust tool/engine. With confirmation it formats the draft,
runs full default verification, and preserves separate uninstrumented controls
and candidates in a new artifact directory. It uses its own target directory,
one build job/test thread, below-normal priority, and restores caller settings.

The controls are the same-source default and PVS-only builds, each checked
against its previously preserved counterpart. The candidates are history
alone and history+PVS, compared against their matching controls. The earlier
three throughput switches are not bundled into these performance comparisons.

Full release suites, strict Clippy, profile/debug-versus-release fingerprints
and compatibility library tests must pass. Policy comparisons at depths 3/4
independently force every candidate bestmove through its control; raw integer
scores are also compared before UCI mate conversion. Node counts and equally
good move/PV choices may differ. This is 80 policy comparisons, not 80 games.
The default-preservation checks remain exact-node/move/PV comparisons.

## Verified Results

Run: `artifacts/quiet-history/20261215-060449-7850800/`.

- Full default, history-only and PVS+history release suites each pass 67 tests,
  with no failures/ignored tests. Formatting, strict default/feature Clippy,
  match-runner checks and the 17 synthetic timing-report scenarios pass.
- The profile/history/PVS/throughput/reference-ordering combination passes
  20 library tests and strict all-target Clippy.
- The new default and PVS-only controls each preserve all 20 depth-3 search
  fingerprints against their saved counterparts: 40 preservation comparisons.
- All 80 policy comparisons and all 80 raw-score comparisons pass at depths
  3/4. Every candidate bestmove was independently forced through its control.
  Bestmoves happen to match across these cases; a few equal-scoring PVs differ.
- Debug/profile and uninstrumented release fingerprints match for both new
  variants, and the reward counters confirm actual learning was exercised.

| Variant / matching control | Depth | Control nodes | Candidate nodes | Reduction | Positions fewer / more / equal |
|---|---:|---:|---:|---:|---|
| History / default | 3 | 171312 | 158006 | 7.8% | 13 / 1 / 6 |
| History / default | 4 | 559890 | 438863 | 21.6% | 16 / 0 / 4 |
| History+PVS / PVS | 3 | 63928 | 53147 | 16.9% | 14 / 1 / 5 |
| History+PVS / PVS | 4 | 278340 | 193988 | 30.3% | 16 / 0 / 4 |

The only depth-3 increase in either comparison is promotion, by two nodes.
Excluding Kiwipete, depth-4 node reductions are 40.7% for history alone and
39.3% when adding history to PVS. The gains are not confined to that large case.
Depth-3 learning counters are 581 rewards/370 penalties for history alone and
631 rewards/448 penalties with PVS. These are operation counts, not time gains.

The targeted PVS depth-3 cases improve: English 6014 to 5335 nodes, Ruy Lopez
3274 to 3163, with unchanged scores/bestmoves. This does not fully erase their
earlier regressions against the original non-PVS values of 4611 and 2937.

### Initial Repeated Internal-Search Timing

After all builds finished, saved uninstrumented release binaries ran seven
serial depth-4 suite rounds per comparison: one excluded warmup and six
measured repeats. Full-suite role order alternated, with each role first on
three measured rounds. Every measured row reproduced its own independently
validated depth/nodes/raw-score/bestmove/PV; cross-role raw scores remained
equal. No compilation or other agent-owned search ran concurrently.

The user reported CMD no longer in use; unrelated background load was not
independently monitored. These timings sum the engine's internal search
elapsed times and exclude process startup and Hash allocation. They are not
the earlier UCI request/response wall-time metric and must not be multiplied
with gains from that differently measured experiment.

| Comparison | Median ratio | Median search-time reduction | Repeat ratio range | Candidate faster repeats |
|---|---:|---:|---|---|
| History / default | 1.2768x | 21.7% | 1.2525-1.2835x | 6/6 |
| History+PVS / PVS | 1.4073x | 28.9% | 1.3911-1.4746x | 6/6 |

Short-case warnings still apply: 72 and 77 of 120 measured pairs respectively
contain a search below 10 ms. Treat tiny individual ratios cautiously. Full
raw rounds, hashes, conditions and repeat summaries are in `timing-suites/`;
its `status.txt` records validation. This is initial repeated local evidence,
not a confidence interval, universal speed claim or Elo estimate.

Main artifacts are `status.txt`, `manifest.json`, `binaries.json`, the stage
logs, `history-dN/` and `pvs-history-dN/` score/node tables, and diagnostic
profiles. The new executables are isolated under this run's `binaries/`.

## First Paired Smoke Match (2026-12-15)

Run: `artifacts/matches/20261215-070006-7778346/`.

The saved PVS+history candidate played the saved PVS-only control: 20 games,
10 color-swapped opening pairs, seed 20261215, one second per move, concurrency
one, Hash 32 MiB, Threads 1, no pondering and a 100 ms CuteChess time margin.
This measures adding history to PVS, not a bundled throughput change.

- Candidate: **9 wins, 6 losses, 5 draws; 11.5/20 (57.5%)**.
- Candidate White: 4 wins, 2 losses, 4 draws (60%); Black: 5 wins, 4 losses,
  1 draw (55%). Opening pairs/colors and completed PGN validate.
- One candidate loss was a **time forfeit**, game 7, as Black after 56.Bxe3.
  This remains a loss; a favorable evaluation does not change the result.
- The reported reference-perspective Elo interval is -52.5 +/-140.4. This
  small smoke sample does not establish a strength gain.

Artifact completion passed, but clock reliability did not pass cleanly.
Promotion is held. See `DEADLINE-AUDIT.md` for the replay findings and limits.

## Fifty-Game Reserve Follow-Up (2026-12-15)

Run: `artifacts/matches/20261215-080853-5798810/`.
Both roles used the opt-in `movetime-overhead` feature with the default 25 ms
reserve; otherwise the comparison remains PVS+history versus PVS-only.
Same 1 s/move, concurrency one, Hash 32 MiB, Threads 1, no pondering and
100 ms allowance. Seed 20261216; 25 color-swapped pairs cycle eight FENs.

- Candidate: **23 wins, 17 losses, 10 draws; 28/50 (56%)**.
- Candidate White: 13-5-7 (66%); Black: 10-12-3 (46%).
- Pair points out of two: one pair at 0, two at 0.5, fifteen at 1, four at
  1.5 and three at 2. Thus seven positive, three negative and fifteen tied pairs.
- No time forfeits or crashes reported. Every one of the 5998 logged replies
  matches a legal PGN move and all completed game results agree.
- Native CuteChess request/reply timings: median 975 ms and p99 978 ms for
  each role. Slowest control reply: 1017 ms; candidate: 1043 ms. Two control
  replies and one candidate reply exceeded 1000 ms; none exceeded 1100 ms.

Audit: `protocol-audit-v2/summary.json` and `replies.jsonl` in the match folder.
The reported candidate-perspective Elo estimate is +41.9 +/-88.4, too broad
to establish a strength gain. Recycled opening pairs further limit inference.
Do not combine this run and the earlier 20-game run as a homogeneous formal
test: the timing policy changed and the opening evidence overlaps.

Decision: retain the candidate as promising. This is a clean practical clock
sample, not proof that the first forfeit was fixed. Defaults remain unchanged.
Next acceptance evidence should use genuinely different opening positions,
then a remaining-clock control; shuffling the same eight starts is not enough.

## Acceptance Still Pending

The English and Ruy Lopez depth-3 PVS regressions are diagnostics, not positions
to tune constants around. Report gains and regressions across the whole set
and independent positions, with and without PVS. A correctness pass does not
prove speed, strength, or improvement on either target position.

The correctness and initial timing gates now support keeping this as a
promising speed candidate. The first paired-opening smoke includes an
unresolved time forfeit; the reserve follow-up is positive with no forfeits.
Broader independent opening and clock evidence remain before default promotion
or strength claims. The original forfeit cause remains unresolved.
If ordering/overhead regresses elsewhere, keep it disabled or reject it.
Changes remain local and uncommitted; no commit, push or release is authorized
by these results alone. The earlier three throughput changes were not bundled
into the timings above and need their own measured composition checks.
