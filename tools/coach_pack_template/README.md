# Shared candidate-pack SPRT contract

All new candidate packs must use run_pack.ps1 + PackSprt.psm1. Builders call
repack.install_template(folder, label, config) after the engine manifest is written.
The clock-lead builder is wired to this installer. Existing released kits and
completed/live experiment folders are never edited or retrofitted.

## Predeclared experiments

- 10+0.1: logistic Elo hypotheses [0,5].
- 60+0.6: logistic Elo hypotheses [0,3].
- alpha=beta=0.05, paired pentanomial likelihood, 750 rounds, 2 games per opening.
- Native syntax: -sprt elo0=0 elo1=5 alpha=0.05 beta=0.05 model=logistic
  and -report penta=true. model=pentanomial is NOT a valid fastchess model name.
- Keep the requested bounds: they ask whether small improvements are credible.
  At a 1500-game cap many tests, especially [0,3], will be inconclusive. Wider
  bounds would ask a different practical-strength question, not improve power
  for the same claim.
- PASS = native sprt_h1, REJECT = sprt_h0, INCONCLUSIVE = completed cap without
  either boundary; interrupted is INCOMPLETE.
- Never infer a boundary from rounded LLR or fastchess's console H1 line:
  v1.8.3-alpha can print H1 on a cap without crossing. Native NDJSON is authority.
- Every invocation/resume gets a new event file: -events is NOT autosaved in config.
- A completed SPRT is not resumable. A fresh fixed-length confirmation must be
  declared before starting, in a separate _fixed1500 output directory.
- Release gate remains full1500 and integer W-D-L: 2*wins+draws >1500.
  Typed/rounded score is only a consistency check; early SPRT PASS cannot release.

## Frozen-byte overlays

Clock lead: old pack run50396229484. G2: old pack run50355775234,
only a NEW60+0.6 retest. The old G2 10s 48.8% dataset stays untouched.
Both overlays preserve exact candidate/control EXE hashes. No Rust/build changes.
Sources, full engine hashes and source run IDs are retained in the manifests.
Old README/launchers are replaced only inside NEW overlay ZIPs.
Download tools/book separately; no GPL engine code is copied.

## CI

coach-pack-sprt.yml tests the integer publisher gate, PowerShell policy and syntax,
repackages existing binaries, and runs artificial native H1/H0/cap smokes.
H1 forced [-1000,-500], H0 forced [500,1000], alpha/beta .05.
Those two tests retain750rounds/1500cap; cap plumbing uses CI-only2rounds.
Identical official3.1.0 EXEs oppose each other. This is not strength evidence.
The original PGO build workflow is manually dispatchable; template-only builder
edits are checked here without rebuilding frozen binaries or repeating clock matches.
No real1500 run, release, tag or protected branch change.
