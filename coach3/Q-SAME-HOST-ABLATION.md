# Same-Host Quiescence Form Ablation

Status: preregistered; validation/results pending. No engine change.

## Why This Experiment

Probe correctness is established, but previous source-form timing comparisons
used different hosted machines. The latest pinned-base signal was mixed/flat,
history was promising, and disabled-default aggregates were near one with a
negative per-position skew. None establishes causal attribution or zero
regression. See [the probe record](Q-LEGAL-PROBE-PLAN.md).

Build-path/crate-identity differences are another possible confound. This
experiment controls the manifest, working source path and target directory,
and includes identical-source rebuilds. It does not assume this confound
actually caused any prior result.

## Frozen Sources

| Source | Commit |
|---|---|
| Reference | `8955614f62dc195717c0a65777f275bfa1a17e56` |
| Before probe | `6e1498aa16291d9959b0f1079482979f0fe5682b` |
| Optional buffer | `361b4b81e61c1ee315570069e959079e9f2df158` |
| Plain buffer | `214523a97ca770618a92ef2cde840b5327cf330b` |
| Profile-only extension | `422e88b94ebd0529e95f22e56008c4a59b46c1c8` |

The current branch's Cargo/lock/Rust source inventory must exactly match the
last source. Historical lockfiles must match. Abort on a mismatch. Historical
engine code is copied only into ephemeral hosted staging, never altered or
published as a new engine. No incompatible code/dependencies are imported.

## Fifteen Builds

- All five sources: ordinary empty-feature default.
- All five sources: `q-tactical-ordering,eval-tables,pvs,quiet-history,movetime-overhead`.
- The last three sources: that history context plus `q-legal-probe`.
- A second independent build of reference/default and reference/history.

Every variant is staged into the same normalized manifest/source path.
Clear only the Coach package from the shared target before each build; retain
dependency caching. Save source hashes, commit, full flags and executable hash.
A/A builds have identical source/flags/paths; binary byte equality is recorded
by hashes, not assumed (for example platform metadata can differ).

The source staging directory is a verified child of a fresh artifacts folder,
not a user directory. Reject links before cleanup. Only native PowerShell
literal-path removal is used, on the validated disposable directory. No local
computer operations occur.

## Gates

- Pure preflight: plan sizes/IDs, paired contexts, A/A inputs, cleanup path
  bounds and fingerprint validation (including row alignment).
- Current ordinary default, ordinary PVS/history and probe-history release
  suites, strict Clippy/format, compatibility and existing UCI/match-runner/
  timing-report sentinels. Engine source is unchanged from the prior
  540-test/744-comparison pass; no old failure is waived.
- Thirteen canonical pairs: four other sources versus reference in each
  ordinary/history context; three probe-history sources versus reference
  history; two A/A pairs.
- Per pair: 20 fixtures at depths 3/4/5, then 32 seeded-walk fixtures at
  depths 4/5, unchanged seed `20261215`. Total 1612 exact external
  depth/node/score/bestmove/legal-PV comparisons.
- Historical sources do not share one rewritten evaluator or move generator.
  Each source builds its own frozen engine; the current independent UCI lab
  drives comparisons. Cross-policy ordinary/history pairs are forbidden.
- Existing operation-counter evidence is carried only for identical source/
  features; this measurement is uninstrumented and does not fabricate a new
  counter-saving result.

## Twenty-Two Diagnostic Timing Pairs

The 13 canonical pairs, plus adjacent Option/plain and plain/profile-only
forms in all three available build contexts (six), plus probe-off/on for
each of the three probe sources (three).

All builds finish first. Each pair gets one excluded warmup and six serial
measured rounds, alternating role order. Measure fixed depth 5 on the unchanged
20-position corpus, with validated fingerprints, per-position medians/ranges,
short-case counts and reference time shares. No timing-based fixture or seed
selection; no statistical independence claim for repeated starts.

Do not pool earlier hosted ratios, multiply them, or declare zero regression
from an aggregate near one. A/A variability and layout effects must inform
interpretation, not become post-hoc thresholds or excuses for negative results.

## Boundaries and Decision

One standard GitHub runner, 45-minute bound, no parallel jobs/searches,
seven-day report-only artifacts. Exclude staged source and executables.
No matches, defaults, releases, versions, main, Coach 2.0/Muse or local files.

This is one preregistered dataset, not a loop until a favorable host appears.
If inconclusive or negative, keep probe disabled and pursue another measured
bottleneck. If history-only benefit persists, retain only that conditional
hypothesis pending appropriate hardware evidence and explicit promotion
approval. The experiment cannot establish an Elo gain.
