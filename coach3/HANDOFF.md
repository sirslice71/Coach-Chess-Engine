# Clock-Lead Candidate: Pending Windows Pack

Branch codex/coach3.2-clock-lead from released v3.1.0/8be187e only.
Protected tags, G2 and PV-delay branches untouched; no releases/defaults changed.
Runtime source42948221cec9cf81a567ec8abb2031f84f9cf4ac, verification50394765198 SUCCESS:
219 full tests/Clippy, OFF37/RC57/815/280/327 exact except additive option declaration,43virtual cases/86runs,30moves activated133extensions, hard limits unchanged and0eligible virtual overshoot.
ClockLeadExtension defaultfalse: fullmove>=13, own>=5s, lead>=max(1s,20%own), depth>=3 recent bestmove change or>=20cp drop. Soft+25%, cap95%unchangedhard, no compounding, mate scores excluded. Plateau delayed only while unstable extension active. Tighter hard polling when eligible.
55% is configured initialsoft/hard, not average elapsed/soft; smoke telemetry will measure observed ratio.
Next: observe Windows pack workflow triggered by this commit. It verifies exact runtime against429 source and green run50394765198, builds PGO candidate, downloads official3.1.0 EXE, proves OFF57 release parity, runs only20games EACH10+0.1 and60+0.6, then packages both1500 launchers. No real1500 run. Record flags/lowest clock/telemetry and source/artifact hashes; don't reroll smoke for score. Metadata-only reprocess if parser needs correction.
