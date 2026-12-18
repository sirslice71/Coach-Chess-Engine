# SPRT Pack Template: Verified, No Production Run Started

Branch: codex/coach3.2-clock-lead. Template code: ff0db817b6f7e703f05bff54b34d7acc547b3d04.
CI: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50402249526
Artifact: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50402249526/artifacts/17273571016

Supersedes the old >50/near-miss exploratory launcher policy for NEW SPRT packs only.
Released binaries, published kits, completed/live matches, G2 branch and tags are untouched.
9 publisher tests,5 policy tests and all PowerShell/Python parse checks PASS.
Native artificial H1 and H0 stopped after4games each with1500cap.
Separate cap plumbing test:4/4games INCONCLUSIVE. All12 legal games,0time/crash/illegal flags.
Identical published3.1.0 binaries; artificial bounds are NOT strength evidence.
Tiny all-balanced sample yields undefined native nElo; raw lines retained, no Elo inference.

## User-facing ZIPs (inside artifact)

- clocklead-sprt-pack.zip SHA256 49c215bff05a10684c3cb94647f37db68d9a15fa85c3615e51df011f5b116cbd
  RUN_CLOCKLEAD_SPRT_10s.cmd and RUN_CLOCKLEAD_SPRT_60s.cmd.
- g2-sprt-pack.zip SHA256 a60adf3ed800a6156106d44daefce9beae229adfab33096dfff6e57f11ce6bb7
  RUN_G2_SPRT_60s.cmd only; exact old G2/RC binaries, not a rebuild.
- Both include RUN_CONFIRM_1500_60s.cmd (SPRT disabled, separate fixed1500 experiment).
- Extract into FRESH folders; old G2 10s48.8% result remains old evidence.
- Reuse/download fastchess v1.8.3-alpha; launcher checks exact EXE hash.
- 18concurrent, Hash16, same paired8moves_v3; lookups/clock precheck/Enter/resume retained.

## Policy

Production rounds750/games2 cap1500. alpha=beta=.05.
10+0.1 logistic Elo[0,5];60+0.6[0,3].
Use -sprt model=logistic AND -report penta=true: logistic is Elo scale,
penta=true selects pentanomial likelihood. model=pentanomial is invalid.
Keep these requested hypotheses; narrow bounds often inconclusive within1500.
Native tournament_finished reason sprt_h1=PASS,sprt_h0=REJECT,completedcap=INCONCLUSIVE.
Do not trust consoleH1text: pinned native build can printH1 at an un-crossed cap.
Unique events files on every resume (-events is not saved in config).
Finished experiments cannot resume; never switch a live/finished run's stopping rule.

## Release gate

Future publisher SOURCE on this branch now requires integer2*wins+draws>1500,
plus exactly1500games, typed-score consistency and existing approval/integrity checks.
Tied1500 with typed50.001%/50.005% is rejected.750.5points is accepted if consistent.
Early SPRT PASS never satisfies full1500. Frozen release-prep/kit not edited.

## Future builders / handoff

Shared source: tools/coach_pack_template (README, module, runner, installer, smoke).
Clock-lead future builder calls install_template after writing engine manifest.
Old PGO workflow remains dispatchable; builder-only changes now use SPRT template CI,
not unnecessary Rust rebuilds/native clock matches. Run50402249429 (triggered by
the workflow-file change itself) was cancelled before any new match/build completed.
No runtime source changed and no real1500 started. Stop here; Sir runs packs.
