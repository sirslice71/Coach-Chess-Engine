# Released OpeningVariety Port

Base:6664bf1551107ccdd4ca2a1ad79038d34dfb6092,from codex/coach-3.0 at task start.
Work branch:codex/coach3-opening-variety ONLY. Frozen reference:releasedCoach2v2.0.0/efc9907e55ab2f4550b71d1cc767c6eb3c0932dd,js/uci/uciengine.js and tests/opening_variety.test.mjs (MIT).

## Scope

Private coach2_search/opening.rs module plus narrow UciSession integration. Existing search/evaluation/clock algorithms and default coach binary remain untouched. All3openingoptions in released order afterClearHash/beforeTelemetry. OpeningVariety defaultsON;OpeningCaroD5 defaultsON;OpeningWeights is released literalstring. Invalidbools silentlyignored;invalidweights emit exactrejectinfo andretainprevioustable;nonnegativefinite relativefloatweights,zeros,SAN/UCI,duplicates,missingrows andsumoverflow preserve released behavior. No environment rollback switches ported.

Explicitstartpos/standardstartFEN+history arms selection. Table selection bypasses searchonlyforclock/movetime withoutdepth;unsupportedgo formsstillrejected. Caro linee4/c6/White2ndmove requirescheck/legal/SEEguard,usingexistingverifiedSEE;book outputisneutralcp0/depth1/nodes1/PV andexistingTelemetryshape. Positionnewgame/unarmed/FENgatingpreserved.

Random draw sequence cannot be identical acrossJavaScriptMath.random andnativeRust:the release exposes no stable seed/algorithmcontract. Use a uniformly mapped53bit fraction fromprocess-seededstandard-libraryRandomState;weightedthreshold/subtraction/defaultweights retain releasedsemantics. No seed UCIoption ordependencyadded. Tests compare all allowedmoves/output,not identical randomsamples.

## Checks

NewRust tests pinall5defaultrow weights and deterministic10000draw grids,boundaries/zero/numberparsing/overflow,transactionalreplacement,threeCaro guard failures,book no-search/position unchanged anddepth-on/off equivalence.
Newfrozenreference gate compares exact optionlines/order/errors andallowedfullbookoutput on100+cases,allWhitefirstmoves/allCaroWhiteresponses,customtables,badvalues,toggles/FEN/history/go/Telemetry. Rustrandomsamplesmustbelong to independentlyreleased-allowedresponses;fallthroughbestmovesmustbelegal. No enginecodeinsidefrozenreference is modified;only searchstubbed forroutechecks,while327commandexistingsearchgate stillruns unmodifiedreference search withOpeningVarietyexplicitlyOFFonbothsides.
Existingoptiongate strengthened to alloptions/exactorder;no unportedoptionexemptions. Existingtimingunitfixtures explicitlydisable newbookdefault tokeepsearchoracles unchanged. CIbranchtriggerenabled hereonly,normalexistinggatesretained. Source/default/lint/runtime results pending;thisdocument is not a passingresult.
