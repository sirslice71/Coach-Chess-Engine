# King Ordering Smoke Result

Date: 2026-12-16.
Source7c7b3173298aa121d39218989b649b4402f4883e,
enginec0201749e6bcf4f7d99a7f4d690a2e299ceeed82.
[Run49839144199](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49839144199),
artifact17022227780. All required pre-match gates and independent validator passed.

Candidate W-L-D:12-15-5,14.5/32points,45.3125%.
White5-6-5;Black7-9-0.2 repetition,1 max-length,2 insufficient-material draws.
32 games/16 color-paired starts,200ms/move,Hash32,Threads1,concurrency1,
ponderOFF,100fullmoves cap,20ms fixedmargin,smoke16 seed20261215.
Same primary packed/history stack;only king-capture-ordering added.
All3740 protocol moves/PVs legally validated;no detected clock/protocol failures.
Both median completed depth7;max manager elapsed177ms reference/176ms candidate.

Same16 starts as earlier smokes,and the king audit mined the packed games:
not held-out evidence. This small result neither proves a regression nor
supports a strength-gain claim. Fixed-depth speed gains remain descriptive,
not automatically better play. Keep king feature experimental,no identical
rerun or default promotion. User now prioritizes Coach2 functional baseline.
