# Frozen Default / Opt-In Probe Boundary

Status: implementation prepared; cloud validation pending. Not accepted.

## Evidence Behind This Change

The [normalized-path ablation](Q-SAME-HOST-ABLATION.md) found the old pre-probe
source near reference and all three shared-refactor disabled forms slower,
while direct Option/plain/profile-form changes were small/mixed. The history
probe was faster, but did not excuse the ordinary-path cost.

Restore the original reference quiescence function as the actual production
method when `q-legal-probe` is absent. Its complete body is copied unchanged
from `8955614f62dc195717c0a65777f275bfa1a17e56`. Compile the experimental
wrapper, generic mode implementation and tactical/probe helpers only when the
feature is enabled or unit tests need the independent oracle. MoveList's new
construction helpers have the same gate. Default features remain empty.

## Intentional Isolation and Oracles

A frozen ordinary production body is deliberately separate from the probe
implementation to preserve code generation, not to allow unchecked search
copies to drift. A literal source guard verifies the complete frozen body,
the original SearchProfile definition and the compile-time helper boundary.

The generic full-mode implementation remains a test-only oracle outside
feature builds. A new dispatcher test compares actual production entry
against full-mode scores, node counts, PVs and repetition state, including
interruption. Existing default and probe feature suites both run, so a shared
oracle change cannot silently redefine the ordinary production behavior.

No evaluation, pruning, clocks, root policy, version, dependency or main change.
Runtime correctness and speed remain unproven until the gates execute.

## Normalized Comparison Builds

The shared harness gains opt-in `-NormalizeBuildPath` for this GitHub-only
probe experiment. Current release suites and lint run on original source
trees. Measurement binaries are then built from byte-verified copies at one
fixed manifest/source path, cleaning only the Coach package between builds.
The independently built UCI driver is saved before cleanup.

Reuse the already-tested path-bound/inventory helpers. Validate disposable
staging and target paths before removal, reject links, exclude staged source
and executable files from artifacts. Record every source inventory/feature
set/hash. Do not normalize source contents, omit code or rewrite old engines.

Add independent rebuilds of current ordinary default/history controls. This
makes eight paired timing contexts: same-source control/probe and pinned
control/probe, pinned ordinary defaults/new defaults, and two A/A controls.
Never infer acceptance from an aggregate near one or invent a threshold after
results. No cross-host percentage pooling.

## Required Gates

- Formatting, strict Clippy, every relevant release suite and compatibility,
  terminal/draw/mate, root restrictions, interruption/history/TT and lifecycle
  sentinels, plus the frozen-source and dispatcher guards.
- Existing 744 fixed/walk exact comparisons, plus two A/A pairs on the same
  depths/corpora: total 992. Keep 20 fixtures at depths 3/4/5 and 32 legal-walk
  fixtures at depths 4/5, seed `20261215`. No fixture or seed changes.
- Profile/instrumentation fingerprints, non-targeted counter equality and
  buffered-append non-increase/strict aggregate saving remain mandatory.
  Generator inventory differences stay explicitly reported.
- Fixed-depth-5 timings only after all builds/tests, one excluded warmup,
  six serial measured rounds with alternating roles, per-position ranges,
  short-case counts and reference time shares in every context.

One standard runner with a 45-minute bound, seven-day report-only artifacts.
No new match, local operations, version/release/default promotion or paid
resources. If this compile-boundary repair does not resolve the concern,
retain the negative evidence and keep the probe disabled; do not repeat the
same run until a favorable host appears.
