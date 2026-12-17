# Saved-Match Validation Correction

Originalrun49955976271,batch0 completed50games Coach3 42W/7D/1L. Postcheck failed at the newly introduced initial-clock assertion expecting60000. Pinned CuteChess1.5.1 TimeControl::initialize uses base+increment,so correct expected clock60600. Source:https://github.com/cutechess/cutechess/blob/v1.5.1/projects/lib/src/timecontrol.cpp . Correct the exact assertion;add8080/default60600/longclock/zero-increment and wrong-clock sentinels. No tolerance widening or engine changes.

Second originalbatch is stillrunning. This queued workflow does NOT launch engines or new games:after the originalworkflow terminates,downloadbothsavedartifacts,replayallPGN/protocol withcorrectedexactclockrule,andpushPGN/summary onlyifallchecks pass. Preserve original failedvalidation and sourceprovenance. No favorable rerolls,seedchanges ordiscardedgames.
