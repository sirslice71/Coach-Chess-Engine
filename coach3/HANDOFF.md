# Current Scoped Handoff: G2 PV-Only Candidate Complete

Branch codex/coach3.2-g2-pvdelay only. No rebase.
Verified runtime source3eae3ea94be410c0daab0d9067cda2be3dd7bbc7.
Final CI50388225368 SUCCESS; all jobs complete, none pending.
Read results/g2-pvdelay/REPORT.md and tools/coach32_pvdelay/MATEPV-PREREGISTRATION.md.

New candidate corrhist-mateguard-matepv is OFF by default and implies G2 medium. Reconstruction-only bounded exact-mate cache: search probes/order/pruning/scores/nodes/bestmoves unchanged. It fixes the pack-setting (KS ON, Hash 16) hist-g11_9 incomplete printed mate PV at depths 11-13; all become legal 14-ply mating lines. Independent mixed-026 full PV12->11.
Frozen 100: score 100 equal versus G2; completePV 99 equal / 1 earlier / 0 later.37 sweep first events unchanged;444 paired rows search-identical.691 paired mate observations identical search fields. Default 215/G2 medium 219/candidate 222 full cargo tests, fmt/Clippy pass.
G2-OFF default KS-ON exact RC dca6839 parity:37/RC57/815/280/327,0differences.
Descriptive timing:100 -0.90%,37 +0.62%, Hash 16 target +0.46%, Hash 64 target -0.33%. No strength/speed claim or games.

Original Muse KS-OFF/Hash 64 mate-SCORE delay is reproduced11->12 and remains. It was NOT a later complete PV (G2 complete12, pawn incomplete through 13). Do not claim the PV cache fixes that search horizon. The previous raw-cutoff relaxation corrhist-mateguard-pvdelay remains rejected (end-e11 regression), not the current candidate.

Parked G2@50aea55 is playing-code-equivalent to released 3.1.0@8be187e plus G2, not literally descended from release. Actual packed Windows control and published EXE give identical37+RC57 output except version name; proof50382941822. Sir's pack is correct and UNCHANGED.
v3.0.0@c9578b6, v3.1.0@8be187e, codex/coach3.2-g2@50aea55,3.1 kit, main and codex/coach-3.0 untouched. No tags/releases/merges/packs/defaults changed during this task.
Do not automatically continue the historical continuous goal. Stop here pending Sir's next instruction; PV-quality candidate only, not a replacement for the G2 pack.

CI references:50382941822(actual control/context/parity),50385346095(TT trace),50386647718(micro),50388225368(full final). Initial50386647599 formatting-only failure superseded; duplicate50382941744 intentionally canceled. Raw artifacts retained30days; committed fixtures/scripts/summaries are reproducible.
