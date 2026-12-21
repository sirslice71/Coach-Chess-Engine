# Datagen Handoff: Fine-Tune Preparation, HOLD TRAINING

Scope: codex/coach4-datagen only, based on Muse45-reviewed 1cb588e.
No engine search/eval/default changes. No training, net matches, merge, tag,
release or coach4/* branch pushes. Long improvement goal remains paused.

Sir's plan: collect 2-3 nights; then explicitly approve short fine-tune from
q1536-w30-sb80-80, test self3 vs control self0. Historical TRAIN_MIX_Q1536
is NOT the approved plan (about 1300 row reuses). Do not invoke it.

Implemented:
- --init-from: weights-only load with new id/fresh Adam/schedule SB1/N,
  width/QB/clip refusal and source SHA. CPU bitwise/forward gate.
  Legacy target profile records source hashes and verified clip0.99;
  unknown legacy clip metadata is refused, never inferred.
- --max-abs-raw / -MaxAbsRaw: optional inclusive raw-cp filter, mates excluded.
  Text/TSV/Zobrist/checkpoint/counts stay aligned; source byte-unchanged;
  independent second-pass self-check. N/kept/dropped recorded.
- Repeated/+ selfplay inputs are one row pool; each source SHA/count in
  manifest; expected passes printed as share*SB*100007936/rows.
- Optional odd 17-knot V2: same 1587 fit /412 chunk holdout, mean sigmoid
  then logit, p clamp .0005..9995. Requested sigmoid400 win RMS:
  V1 3.711414 pp, V2 3.405581 pp. Native Q continuity 4.173469/4.090065.
  Maps are ODbL, no extra source FENs/rows published, no map auto-switched.
- Latest Python selector requires COMPLETE, rejects INCOMPLETE/old schema/
  malformed/zero-game/training-only copies.
- Approval/idle-gated TRAIN_FINETUNE_TEST + RUN_FINETUNE_MATCHES_8s.
  Exact IDs/options in README. Existing SPRT, frozen BEST for both, NoPromote;
  history kind "fine-tune test", side-by-side result and approximate delta.
  Leela entropy/multithreaded shuffle cannot guarantee identical data order.
  Only selfplay staging/mixing use shared seed; both Leela buffers256 MB.

No new production filtered output has been created. Existing source and
G:\nnue-data\selfplay-relabel\run-20261220-003515-438-leela-v1 remain untouched.
Use RELABEL_FINETUNE_LATEST.cmd after each completed night to produce V1,
uniform raw400 pools. Full cmd.exe commands in coach4/datagen/README.md.
Do not start training or matches until Sir explicitly says to.

CI and final SHA are recorded in the result report added for this task.

Verification baseline: be970767d36b4cc28b0c183fd7704880e29c066f,
Windows/Linux CI50710642452 both green, 217/266 Rust +7 trainer CPU,
strict lint and PowerShell5.1/7. Closing commit adds actual-rewriter raw400
boundary/mate fixture: 3 kept/3 dropped, source unchanged, zero teacher calls.
See coach4/results/finetune-prep-20261220/REPORT.md and checks.json.
The final delivery names the closing-commit CI run. No defaults or engine
code changed in the closing commit.
