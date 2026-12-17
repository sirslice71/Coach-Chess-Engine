# Coach3 Long-Clock Match

User-authorized harness-only experiment on codex/coach3-long-match. No writes to codex/coach-3.0 or engine code. Coach3 pinned38ed55f51395ba6ae4ee97512aea7725664bf33f,binarycoach2-uci/featurecoach2-search. Released Coach2v2.0.0 efc9907e55ab2f4550b71d1cc767c6eb3c0932dd unmodified Node24. Independent checkouts/build directory.

100games/50distinct12ply openings,eachoncepercolor:original24unchanged plus26preregistered additions. Two sequential50game batches,openingoffset0/25,onegameatatime,eachbatch<=300minutes. 60seconds+0.6seconds per move,Hash256MBboth,OpeningVarietyfalse,ponderoff,timemargin0,seed20261217,max150moves,noresignationadjudication,pinnedCuteChess1.5.1/archivehash unchanged. Standard hosted Windows only. No reordering/rerolling/enginepatches/defaultpromotion.

Runner inputs BaseSeconds(default8),IncrementSeconds(default0.08),Games(default48),OpeningOffset(default0). Original24openings and48gameCI command unchanged. Preparer supports exact paired subsets of extendedstarts;validator independently checks chosenclock/config/first-ownclock,settings,allpositions/PVs/replies,PGNstarts/colors/results/move cap. Existing fail-on-forfeit/crash/illegal/rejected behavior preserved. All sentinels mustpassbeforelaunch;exactplayedbinary mustpass released327command UCI gate.

Report W/D/L and score,paired-score normal95% interval transformed toElo(same policy as originalmatch),time/crash/illegalcounts and configuration/source/binary/openinghashes. Aggregate revalidates bothrawtranscripts,all100PGN games and50unique starts. Save PGN/summary/openings on thisbranchonly;rawprotocol seven-day artifacts,no binaries. Comparisonwith39W/6D/3L at8+0.08 isdescriptive:source newer,26newstarts,hostdifferences;notisolatedclockeffect orpreciseElo.

This commit preregisters settings and runs only harnesspreflight. A later [run-long-match] commit launches the oneboundedmatch. Stop afterreporting;do notresume continuousengineimprovementgoal.
