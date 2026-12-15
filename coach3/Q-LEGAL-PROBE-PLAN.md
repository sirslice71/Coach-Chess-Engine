# Quiescence Legal-Probe / Deferred Buffering Plan

Status: research plan only. Not implemented, tested or accepted.

## Evidence and Hypothesis

The isolated filter, tables and unused-check-eval paths have completed
independent/incremental cloud gates. The filter was the largest clear hosted
signal; table arithmetic added a consistent incremental signal. The check-eval
skip removed about 9-10% of calls but only showed about 1.5-2.3% throughput
gain. Do not repeat unchanged experiments or infer proportional speed from
operation counts.

The current quiescence path still builds a complete legal MoveList before
terminal/draw/static/stand-pat checks. Many stored quiet moves are later
discarded. Hypothesis: a short-circuit legal-move existence probe can preserve
terminal detection without constructing the full move buffer; construct only
the already-searched tactical subset if a non-check node actually needs it.

This may add generator calls and lose time. Measure rather than assume.

## Proposed Opt-In Change

- New `q-legal-probe` Cargo feature, absent from default features.
- For non-check quiescence, probe for any legal move using the existing
  cozy-chess callback's early-stop facility. No legal move still means
  stalemate, never infer this from an empty tactical subset.
- Retain terminal-before-draw priority and the current static evaluation,
  maximum-ply fallback and stand-pat decisions in the same semantic order.
- Only after a non-check node needs child searches, fill a buffer with the
  exact current `is_tactical` predicate. Do not add SEE, delta/futility,
  depth truncation, new pruning or a new definition of captures.
- In check, retain full legal move generation and every quiet evasion.
- Keep both modes independently callable in unit tests, preferably one shared
  quiescence implementation with a compile-time boolean. Avoid duplicated
  search bodies that could drift apart. Normal builds select false.
- Safe fixed-capacity MoveList construction only; no unsafe/uninitialized
  storage, make/unmake rewrite, external engine code or dependency change.

## Counter Semantics

Measure actual legal-generator invocations and callback move inventories,
including the early probe. Do not label fewer retained moves as fewer legal
moves generated. A tactical constructor may still enumerate all legal batches.

Add a precise buffered-move-append counter covering ordinary and tactical
buffers, plus legal-probe counters. Buffer appends must not increase in any
fixture and must decrease in aggregate in each primary context. They do not
count compiler-emitted array initialization or claim physical bytes saved.
Generator calls/inventories may legitimately change; classify those changes
explicitly instead of exempting unrelated search/history/eval counters.

## Required Gates Before Timing

- Frozen full-generation/filter behavior as independent oracle.
- Exact legal/tactical sequences on special-move fixtures and deterministic
  legal walks: promotions/underpromotions, EP/pinned EP, quiet-only positions,
  stalemate, mate-before-rule50, check-only quiet evasions and ply-cap cases.
- Same-source old/new quiescence modes: equal scores, nodes, legal PVs and
  balanced repetition/history state across ordinary, draw and interrupted
  searches. No terminal or draw result changes.
- Full strict formatting/Clippy, release suites, compatibility, root-filter,
  interruption/recovery, TT/history, mate-distance and UCI lifecycle sentinels.
- Primary incremental control is `q-tactical-ordering,eval-tables`, with/
  without PVS/history/reserve; add only the new probe feature. Exclude the
  smaller check-eval skip from primary comparisons to keep one treatment.
- Keep existing 496 fixed/walk comparisons against matched pinned and
  same-source controls. Also explicitly compare actual empty-feature default
  and ordinary history builds to pinned source: 120 fixed-corpus plus 128
  walk comparisons. Total 744, with the unchanged seed/depth policy.
  This is needed because the shared quiescence implementation changes source
  even when the new feature is disabled.

Only then collect serial alternating uninstrumented repeats with per-position
time shares/short-case limits. Shared-runner timings remain descriptive.
Counter savings or correct searches alone cannot establish a useful speedup.

## Next Decision

If neutral/slower, leave the feature disabled and record the failed hypothesis.
If promising, keep it opt-in and broaden evidence before promotion. Do not
change engine defaults, evaluation knowledge, clocks, versions, main, Coach 2.0,
Muse's files or local engines. No match is part of this probe. Current results
and this plan live only on the authorized Coach 3 branch.
