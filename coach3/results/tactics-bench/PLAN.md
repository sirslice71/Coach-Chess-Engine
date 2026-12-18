# Frozen-release tactics diagnostic

Base: c9578b6a66c74c3d269db01d9be2b978589b0379. No engine code/default changes or games.

Exact release and existing PGO x86-64-v3 pack binaries; Rust 1.100.1. KS source bbfcf8405cce16444084eaf9fc1c2ed73fb43300 with KingSafety=true; NPH half source 655af3c98719c7b10204dfb2095442bec8ce197e; G2 e42696937ad5dcb3ccb85b79022ccf6de9a0defb.

Hash 16, intrinsic one-thread search, OpeningVariety=false, TimeManagerV2=false; other runtime defaults unchanged. python-chess chess==1.11.2. Unique game identity guarantees ucinewgame before every position. Two 1-second repeats and two depth-10 repeats; nodes pass is unsupported by v3.0.0. Never interpret its protocol refusal as a failed tactic.

STS: upstream original-points STS1-STS15_LAN_v3.epd, not v4-v6; pinned source and MIT notice recorded by preparation. Scores parsed from c0 and independently checked against c8/c9.

WAC: requested Albert Silver 2018 cleaned revision (201 originally, subsequently 200), not classic WAC-300. WACSilver200.epd is skipped unless explicit licence permission is verified; no substitute or invented SHA. The original author thread is https://talkchess.com/viewtopic.php?t=67469 .

Sixteen shards per pass, with all four engines sharing each runner sequentially; order reverses on repeat two. No concurrent searches within a runner. Raw rows include move, points, solved, depth, nodes, cp/mate score, legal PV, time, FEN and provenance manifest. Fixed-depth repeats compare all deterministic fields; timed variation is descriptive hosted-runner noise, not an Elo estimate. The 1,500-game pack rule still decides.
