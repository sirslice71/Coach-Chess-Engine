# Coach3 Versus Released Coach2: 100 Games At 60+0.6

- Coach3 source:38ed55f51395ba6ae4ee97512aea7725664bf33f;binary coach2-uci,--features coach2-search.
- Coach2 source:efc9907e55ab2f4550b71d1cc767c6eb3c0932dd,released v2.0.0,unmodified Node24.
- Hash256MB both;one game at a time;no pondering;OpeningVariety off;
  zero time margin;150-move cap;pinned CuteChess1.5.1;50 unique paired starts.
- Coach3:**81 wins,14 draws,5 losses**.
- Score:**88.00%**.
- Elo estimate:**346.1**,approximate95% interval
  **[274.3,451.9]** using opening-pair score variance.
- Time losses/crashes/illegal moves/rejected commands:**0/0/0/0**.
- Validation:PASS,all100PGN games replayed;every protocol position,PV,bestmove,
  pairedstart,color,increment,initialclock,Hash and engine-setting check passed.

## Validation Correction

Original match job postchecks failed because the new validator expected
60000ms at the first move. CuteChess1.5.1 initializes Fischer clocks with
base plus one increment:60600ms. Saved transcripts were revalidated with
that exact upstream rule;no clock tolerance was widened and no games replayed.

## Comparison And Limits

Earlier8+0.08 result:39W/6D/3L,87.5%,48games at54fd41c.
This run reuses those24 starts and adds26,once per color.
Source now38ed55f includes transparent speed work;hosts also differ.
Do not attribute score difference solely to clock,combine both samples as
independent evidence,claim a precise rating or promote defaults.

PGN:match.pgn. Full configs,per-batch protocol stats and confidence
calculation:summary.json. Raw protocol transcripts retained in workflow
artifacts for7days;no engine or test-tool binaries committed.
