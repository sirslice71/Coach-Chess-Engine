# Latest Checkpoint: SPRT Pack Overlays

See [SPRT results](results/pack-sprt-20261218/REPORT.md). CI50402249526 SUCCESS; no pending jobs.
New artifact17273571016 contains clocklead-sprt-pack.zip and fresh g2-sprt-pack.zip (60s retest only).
All future packs use tools/coach_pack_template; old pack notes below are historical, not current stopping policy.
Native pentanomial SPRT [0,5]10s/[0,3]60s, alpha/beta.05,1500cap. H1PASS/H0REJECT/capINCONCLUSIVE.
SPRT PASS is not release approval: full1500 and computed2W+D>1500 still required by publisher.
No engine/default/tag/release-kit/G2-branch changes. No real1500 started. Stop until Sir runs packs.

---

# Clock-Lead Candidate: Ready For Sir's PC

Only branch codex/coach3.2-clock-lead from v3.1.0/8be187e.
Runtime42948221cec9cf81a567ec8abb2031f84f9cf4ac; pack sourcefc6e3591da03187063028701da5090a96d522ae9.
Verification50394765198 SUCCESS (219 full tests, lint, off37/RC57/815/280/327,43virtual cases/86runs).
Windows PGO/smoke50396229484 SUCCESS; artifact coach32-clocklead-pack17271497862. No jobs pending.

ClockLeadExtension defaultfalse. After move12, own>=5s, lead>=max(1s,20%own), depth>=3 + recent bestmove change or>=20cp drop: soft+25% capped95%UNCHANGEDhard, no compounding; eligible hard polling tighter; temporary plateau deferral only while unstable extension applies. Mate scores excluded. No evaluator/search-strength/default/version change.
Smoke20 EACH at10+0.1 and60+0.6:10W/1D/9L and6W/8D/6L,0time/crash/illegal flags. Lowest observed pre-move clock either side3.115s/16.476s.25/11moves activated extensions. Smoke only, not acceptance.
55%is initialsoft/hard, NOT averageelapsed/soft. Baseline measuredelapsed/initialsoft74.89%/88.95%; no claim about final dynamicsoft/Lichess universal average.

Pack official3.1.0 EXE vs PGO candidate; Hash16,KStrue,TMV2false,OVfalse,18concurrent. Both CMD launchers1500games/750pairs; sameKS lookup/check/resume/pentanomial layout. No real1500 started.
CandidateSHA70812a63362bde98dc4435a75577c3cacd7fb688afab44b90ba13f27df0f6206; ZIP3a71f32d531bd21645d21a9fda3451ceb1317405127cbfdb99c3004ac1ff6063.
Read results/clock-lead/REPORT.md, verification.json and pack.json. Raw PGNs/logs/clock-metrics retained in artifact30days.

Protected release tags,3.1 kit,G2@50aea55 and PV-delay@896657b unchanged. No new tag/release/default/merge. No automatic continuous-goal resumption. Stop pending Sir's pack result; don't reroll smokes for score.
