# Clock-lead candidate from released3.1.0

Base8be187e301062810d0acd5d743971f54d37ff70b; branch codex/coach3.2-clock-lead only.
No G2/PV-cache/non-pawn code, no tag/release/default change, no real1500-game run.

ClockLeadExtension UCI check defaultfalse; stricttrue/false only.
Eligibility: clock-controlled go only, fullmove>=13, own clock>=5000ms, opponent clock>0, finite nonnegative increments, own-opponent >= max(1000ms,20%of own).
Instability: depth>=3 and best move changed in current or previous iteration, or finite score fell>=20cp.
Action: extend current iteration-derived soft span25%, capped95%of unchanged hard span, never reduce old soft; no compounding. Mate/singlemove shortcuts unchanged. Defer plateau stop only while this gated instability extension is active and extended soft hasn't arrived.
Poll the SAME hard deadline at every search check when eligible, including root PVS boundary, to reduce overshoot risk. This isn't an OS scheduling guarantee of zero time loss. All low-clock reserve/overhead, hard allocation, other stop policies and position/eval/search logic unchanged.
Record actual activation counts via extra info string only with Telemetry=true AND optionon.
Candidate on vs official3.1.0 EXE, Hash16, TMV2false, KStrue, OVfalse, 8moves_v3,20paired smoke games at EACH10+0.1 and60+0.6, concurrency4. Pack1500 each, concurrency18, same CMD/layout/resume/precheck/pentanomial policy asKS. No real1500 run.
Acceptance proof: raw search37 and RC57 identical OFF, plus815/280/327 regression packs, excluding ONLY the separately asserted additive UCI option declaration. Full cargo suites/lint and virtual safety probes.
55%is configured INITIALsoft/(alloc-5), not measured averageelapsed/soft. Measure latter in baseline smoke telemetry, split by clock/opening/midgame/stop reason; don't assert an unmeasured number.
