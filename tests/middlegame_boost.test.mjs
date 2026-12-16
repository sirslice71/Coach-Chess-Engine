//======================================================
// middlegame_boost.test.mjs -- MiddlegameBoost (Craig 2026-12-10):
// optional extra time on fullmoves 9-20 while many pieces remain.
// Default 0 must reproduce the old allocation exactly.
//======================================================

import test from "node:test";
import assert from "node:assert/strict";

import {
    allocateMoveTime,
    middlegameBoostApplies,
    clampMiddlegameBoost,
    UciSession
} from "../js/uci/uciengine.js";

const quiet = fn => { const l = console.log; console.log = () => {}; try { return fn(); } finally { console.log = l; } };

const FULL = 7840;          // starting material (both sides)
const MATERIALS = [FULL, 6500, 4704, 4000, 2500];
const MOVES = [1, 5, 8, 9, 12, 15, 20, 21, 30, 45];
const CLOCKS = [
    { wtime: 150000, btime: 150000, winc: 2000, binc: 2000 },
    { wtime: 60000, btime: 60000, winc: 1000, binc: 1000 },
    { wtime: 300000, btime: 300000, winc: 0, binc: 0 },
    { wtime: 9000, btime: 9000, winc: 100, binc: 100 },
    { wtime: 4000, btime: 4000, winc: 0, binc: 0 }
];

function* cases() {
    for (const c of CLOCKS) for (const fullMoveNumber of MOVES) for (const totalMaterial of MATERIALS)
        for (const sideToMove of [1, -1]) for (const legalMoveCount of [8, 30, 40]) for (const captureCount of [0, 4, 7])
            yield { ...c, sideToMove, fullMoveNumber, totalMaterial, legalMoveCount, captureCount, inCheck: captureCount === 7 };
}

// Reference: the same function at parent c8caf56 (path supplied by the harness)
// is compared in tools; here we pin the invariant that boost 0 == no argument.
test("boost 0 gives exactly the allocation without the option", () => {
    let n = 0;
    for (const a of cases()) {
        assert.equal(allocateMoveTime({ ...a, middlegameBoostPct: 0 }), allocateMoveTime(a));
        n++;
    }
    assert.ok(n > 1000);
});

test("boost 50 raises allocation only on moves 9-20 with material, never past the clock cap", () => {
    let raised = 0;
    for (const a of cases()) {
        const base = allocateMoveTime(a);
        const boosted = allocateMoveTime({ ...a, middlegameBoostPct: 50 });
        const remaining = a.sideToMove > 0 ? a.wtime : a.btime;
        const applies = middlegameBoostApplies({ fullMoveNumber: a.fullMoveNumber, totalMaterial: a.totalMaterial, remainingTime: remaining });
        if (!applies) {
            assert.equal(boosted, base, JSON.stringify(a));
        } else {
            assert.ok(boosted >= base);
            assert.ok(boosted <= Math.ceil(base * 1.5) + 1);
            if (boosted > base) raised++;
        }
        // Never more than 20% of the clock (the existing per-move cap).
        assert.ok(boosted <= Math.floor(remaining * 0.20) + 1, JSON.stringify(a));
    }
    assert.ok(raised > 100, "boost should fire in the window, raised " + raised);
});

test("window edges: 8 and 21 untouched, 9 and 20 boosted; low clock and thin material untouched", () => {
    const a = { sideToMove: 1, wtime: 150000, btime: 150000, winc: 2000, binc: 2000, totalMaterial: FULL, legalMoveCount: 30, captureCount: 0 };
    for (const [m, up] of [[8, false], [9, true], [20, true], [21, false]]) {
        const b = allocateMoveTime({ ...a, fullMoveNumber: m });
        const c = allocateMoveTime({ ...a, fullMoveNumber: m, middlegameBoostPct: 50 });
        assert.equal(c > b, up, "move " + m);
    }
    const low = { ...a, wtime: 8000, btime: 8000, fullMoveNumber: 12 };
    assert.equal(allocateMoveTime({ ...low, middlegameBoostPct: 50 }), allocateMoveTime(low));
    const thin = { ...a, totalMaterial: 4000, fullMoveNumber: 12 };
    assert.equal(allocateMoveTime({ ...thin, middlegameBoostPct: 50 }), allocateMoveTime(thin));
});

test("MiddlegameBoost option: advertised, parsed, clamped, rejected", () => {
    assert.equal(clampMiddlegameBoost("25"), 25);
    assert.equal(clampMiddlegameBoost("-5"), -5);
    assert.equal(clampMiddlegameBoost("-25"), -25);
    assert.equal(clampMiddlegameBoost("-80"), -50);
    assert.equal(clampMiddlegameBoost("500"), 100);
    assert.equal(clampMiddlegameBoost("nope"), null);

    const s = new UciSession();
    const uci = quiet(() => s.handleCommand("uci"));
    assert.ok(uci.includes("option name MiddlegameBoost type spin default 0 min -50 max 100"));
    assert.deepEqual(quiet(() => s.handleCommand("setoption name MiddlegameBoost value 50")), []);
    assert.equal(s.middlegameBoostPct, 50);
    const bad = quiet(() => s.handleCommand("setoption name MiddlegameBoost value nope"));
    assert.ok(bad.some(l => /MiddlegameBoost rejected/.test(l)));
    assert.equal(s.middlegameBoostPct, 50);
});

test("telemetry reports fullmove and boost; clock search allocation grows with the boost", () => {
    // Move 12, full material, White to move.
    const fen = "r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N1PN2/PP2BPPP/R2QKB1R w KQ - 0 12";
    const allocs = {};
    for (const pct of [0, 50]) {
        const s = new UciSession();
        quiet(() => s.handleCommand("setoption name Telemetry value true"));
        quiet(() => s.handleCommand("setoption name MiddlegameBoost value " + pct));
        quiet(() => s.handleCommand("position fen " + fen));
        const out = quiet(() => s.handleCommand("go wtime 20000 btime 20000 winc 200 binc 200"));
        const line = out.find(l => l.startsWith("info string time"));
        assert.match(line, new RegExp("fullmove 12 boost " + pct + "( gatemin \\d+)?$"));
        allocs[pct] = Number(/alloc (\d+)/.exec(line)[1]);
        assert.ok(out.at(-1).startsWith("bestmove "));
    }
    assert.ok(allocs[50] > allocs[0] * 1.3, JSON.stringify(allocs));
});

test("negative boost -25 lowers allocation only on moves 9-20 with material, never below the minimum floor", () => {
    let lowered = 0;
    for (const a of cases()) {
        const base = allocateMoveTime(a);
        const cut = allocateMoveTime({ ...a, middlegameBoostPct: -25 });
        const remaining = a.sideToMove > 0 ? a.wtime : a.btime;
        const applies = middlegameBoostApplies({ fullMoveNumber: a.fullMoveNumber, totalMaterial: a.totalMaterial, remainingTime: remaining });
        if (!applies) {
            assert.equal(cut, base, JSON.stringify(a));
        } else {
            assert.ok(cut <= base, JSON.stringify(a));
            assert.ok(cut >= Math.floor(base * 0.75) - 1, JSON.stringify(a));
            if (cut < base) lowered++;
        }
        assert.ok(cut >= 1);
        // -50 is the floor of the option range and still never below the -50 cut
        const half = allocateMoveTime({ ...a, middlegameBoostPct: -50 });
        assert.ok(half <= cut && half >= 1, JSON.stringify(a));
    }
    assert.ok(lowered > 100, "negative boost should fire in the window, lowered " + lowered);
});

test("negative boost: window edges, telemetry and setoption", () => {
    const a = { sideToMove: 1, wtime: 150000, btime: 150000, winc: 2000, binc: 2000, totalMaterial: FULL, legalMoveCount: 30, captureCount: 0 };
    for (const [m, down] of [[8, false], [9, true], [20, true], [21, false]]) {
        const b = allocateMoveTime({ ...a, fullMoveNumber: m });
        const c = allocateMoveTime({ ...a, fullMoveNumber: m, middlegameBoostPct: -25 });
        assert.equal(c < b, down, "move " + m);
    }
    const s = new UciSession();
    assert.deepEqual(quiet(() => s.handleCommand("setoption name MiddlegameBoost value -25")), []);
    assert.equal(s.middlegameBoostPct, -25);
    quiet(() => s.handleCommand("setoption name MiddlegameBoost value -500"));
    assert.equal(s.middlegameBoostPct, -50);
    const fen = "r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N1PN2/PP2BPPP/R2QKB1R w KQ - 0 12";
    const allocs = {};
    for (const pct of [0, -25]) {
        const t = new UciSession();
        quiet(() => t.handleCommand("setoption name Telemetry value true"));
        quiet(() => t.handleCommand("setoption name MiddlegameBoost value " + pct));
        quiet(() => t.handleCommand("position fen " + fen));
        const out = quiet(() => t.handleCommand("go wtime 20000 btime 20000 winc 200 binc 200"));
        const line = out.find(l => l.startsWith("info string time"));
        assert.match(line, new RegExp("fullmove 12 boost " + pct + "( gatemin \\d+)?$"));
        allocs[pct] = Number(/alloc (\d+)/.exec(line)[1]);
    }
    assert.ok(allocs[-25] < allocs[0] * 0.85, JSON.stringify(allocs));
});
