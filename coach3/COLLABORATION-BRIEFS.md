# Coach 3.0 Collaboration Briefs

Date: 2026-12-16. Proposed assignments for the user to share;not dispatched.
Common reference: Coach2.0.0,efc9907e55ab2f4550b71d1cc767c6eb3c0932dd/v2.0.0.
Rust work: codex/coach-3.0,coach3/. Current goal: [CONTINUOUS-GOAL.md](CONTINUOUS-GOAL.md).

## Muse: Coach2 Semantics And Reference Export

Please document the exact released Coach2 behavior that Rust3 must carry forward.
Work from the pinned release,not an uncommitted/newer working engine.

First deliverables:
- Feature/dependency inventory with source symbols,defaults/UCI/env options,
  rollback switches,known caveats and the regression tests for each feature.
- Evaluation component map:material/PST/phase/mobility/pawns/minors/rooks/
  draw scaling/king/castling history,weights,sign conventions and rounding.
- A reproducible reference exporter and small audited JSONL corpus,preferably
  using existing debug hooks without editing released engine behavior.
  Each row must contain source SHA,settings,initial FEN/full move history,
  expected final FEN/side,history-sensitive state,term outputs,phase and total.
  Preserve castling rights and full histories. The released evaluation is a
  function of placement/rights;its castling-history labels are geometric,
  not hidden flags. Full history is essential to search/draw-rights tests.
  State whether contributions are raw,weighted,tapered or scaled;avoid silently
  attributing aggregate rounding to arbitrary terms.
- Document true-clock allocation and unfinished-iteration/fallback semantics
  for the later clock port. List disabled/skipped tests and why they are skipped.

Use a separate branch/worktree or provide a reviewable patch/artifact.
Do not alter the release/tag,main,shared Muse working files or Codex Rust branch.
No untested changes folded into reference output. No new strength tuning needed.
Return brief findings,paths,commit hashes,commands and actual checks performed.

## Claude: Independent Port And Test Auditor

Please independently challenge the Coach2-to-Rust port plan and subsequent diffs.
Start with the pinned Coach2 source and shared corpus;do not rely only on Muse's
or Codex's summary or mirror their implementation as the sole oracle.

First deliverables:
- Identify omitted behavior/state,ambiguous oracle policies and unsafe assumptions.
- Review colour flips,integer division/taper rounding,promotions,castling history,
  stopper caps,endgame scaling and evaluation-term interactions.
- Propose adversarial legal full-history fixtures with a precise expected
  invariant and source rationale,including cases outside the tuning/match sets.
- Audit tests for false-green wrappers,skips,missing suites,coupled oracles,
  score-bound versus exact-score confusion and mate-distance conventions.
- Later review LMR/null-move/SEE/singular/root verification,TT/draw rights and
  interruption/time accounting. Distinguish a legitimate algorithm difference
  from a correctness failure.

Report findings by severity with source lines/reproducer/expected behavior.
Say what was actually rerun versus only inspected. No simultaneous Rust
implementation edits or independent benchmark runs competing for the same host.

## Codex: Rust Implementation And Integration

Own the Rust port,component parity harness,cloud CI,feature isolation,regression
gates,benchmarks and paired matches. Consume independently reviewed reference
data,resolve discrepancies before tuning,and maintain improvement ledger.
Coordinate one code owner per file/experiment;integrate collaborators' work
through reviewed commits,not concurrent edits to the same branch.

All three should retain negative evidence,avoid additive Elo claims and treat
reference/data correctness as a prerequisite to performance or strength claims.

## Deliveries Received

2026-12-16:user supplied Claude Audit1/22fixtures and Muse's125case reference
pack. Scope/verification limits and next integration are tracked in
[PORT-AUDIT1-DECISIONS.md](PORT-AUDIT1-DECISIONS.md). Corpus-derived symmetry
claims are not universal;add the independent passed-pawn/edge witnesses.

## Continuous Claude Goal

Ready-to-share [CLAUDE-CONTINUOUS-GOAL.md](CLAUDE-CONTINUOUS-GOAL.md) defines
independent continuous review/adversarial gates,not a second Rust implementation.
Prepared at the user's request;must be started in Claude,not dispatched here.
