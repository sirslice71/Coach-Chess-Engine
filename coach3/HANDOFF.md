# Current Scoped Handoff: G2 PV-quality Candidate

Work branch codex/coach3.2-g2-pvdelay only, from50aea55; no rebases.
Do not write v3.0.0, v3.1.0, main, codex/coach-3.0, codex/coach3.2-g2 or the3.1 kit.
3.1.0 is released at8be187e. Parked G2 remains50aea55 and is NOT replaced.

Latest runtime source 3eae3ea94be410c0daab0d9067cda2be3dd7bbc7. Full gate IN PROGRESS: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50388225368
Observe this run; do not restart it because a poll times out. No games authorized.

Completed:
-07c8bf4 / run50382941822 green: actual packed control vs downloaded published3.1.0 EXE, all search37 and RC57 stdout equal except the UCI id-name version line. Source proof32files, only G2 runtime difference plus Cargo own version/PGO flag. Not literal ancestry: both branch fromdca6839.
-Original Muse KS-OFF Hash64 hist-g11_9 reproduced exactly (pawn first mate11, G2 firstmate12), but G2 first complete mating PV12 and pawn none through13. It's a SCORE delay, not that PV delay.
-Pack KS-ON Hash16: G2 first mate11 but TT-reconstructed PV incomplete through13; pawn first mate/completePV13.
-Trace run50385346095 green: exact-mate TT entries replaced by non-exact bounds, and later hash collision truncates PV. Cached static eval1cp change starts iteration4; search-window paths diverge iteration5(KS on)/6(KS off). No mate-band overflow.
-Micro run50386647718 green: new feature corrhist-mateguard-matepv fixes Hash16 depth11/12/13 PV to legal14ply mate without any score/bestmove/node/stat changes. Raw37 unchanged. Target four alternating repeats median +0.455%time. Full candidate tests222 and Clippy pass in micro after rustfmt.

Candidate: bounded lazy4096-entry exact-mate side cache, read ONLY by final PV reconstruction. It never influences TT search probes/replacement, move ordering or cutoffs. Candidate must validate legal winner/mate distance/root bestmove/rule draws; otherwise preserve existing PV. Feature OFF by default, implies G2medium. No guard threshold/default changed. This is a PV-quality candidate, NOT evidence of playing-strength improvement.
Prior corrhist-mateguard-pvdelay raw-cutoff relaxation remains REJECTED (end-e11 regression) and is not used by the new candidate build.

Current full gate run50388225368: default/medium/candidate full tests, fmt/Clippy, exact disabled37/RC57+815/280/327 parity, frozen100 depth1..16 first-event method,37UCI fresh depth1..12, Hash64 target through16. Aggregate asserts before/after search fields and nodes identical, no loss of a complete PV. Timings descriptive only.
Once complete: retrieve artifacts/log summaries, record source/run IDs, before/after first-event tables/time%, update report and this handoff, verify protected refs unchanged, then stop. No pack/tag/release/default/strength match.

An initial full gate50386647599 failed formatting only before compiling; source was canonically formatted by the micro workflow and committed at3eae3ea. The current full gate must pass; do not waive it.
An unchanged full diagnostic was automatically triggered as50382941744; intentionally canceled to avoid duplicate work. Trigger paths are now explicit.
