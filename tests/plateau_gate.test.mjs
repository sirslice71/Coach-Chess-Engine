//======================================================
// plateau_gate.test.mjs -- time-aware root-plateau gate and
// time telemetry (Lichess time-management audit, 2026-12-09).
//======================================================

import test from "node:test";
import assert from "node:assert/strict";

import {
    createEngineCore,
    plateauGateFor,
    PLATEAU_GATE_MIN_FRACTION,
    PLATEAU_GATE_MIN_CLOCK_MS,
    UciSession
} from "../js/uci/uciengine.js";

const PLATEAU_FEN =
    "r1b1k2r/1pp1qppp/p1p5/8/4n3/2PN4/PPP1QPPP/R1B2RK1 b kq - 3 11";

test("plateau gate is off without increment, on a low clock, or when disabled", () => {

    const base = { remainingTime: 300000, budgetMs: 10000, searchStartMs: 0 };

    assert.equal(plateauGateFor({ ...base, increment: 0 }), null);
    assert.equal(
        plateauGateFor({ ...base, increment: 3000, remainingTime: PLATEAU_GATE_MIN_CLOCK_MS - 1 }),
        null
    );
    assert.equal(plateauGateFor({ ...base, increment: 3000, enabled: false }), null);
    assert.notEqual(plateauGateFor({ ...base, increment: 0, noIncrement: true }), null);

});

test("plateau gate minimum is max(increment, fraction of budget)", () => {

    const g1 = plateauGateFor({ remainingTime: 300000, increment: 3000, budgetMs: 20000, searchStartMs: 100 });
    assert.equal(g1.minStopMs, 100 + PLATEAU_GATE_MIN_FRACTION * 20000);

    const g2 = plateauGateFor({ remainingTime: 300000, increment: 3000, budgetMs: 4000, searchStartMs: 100 });
    assert.equal(g2.minStopMs, 100 + 3000);

});

// The depth at which the plateau stop fires (and the move) depends on
// search shape: queued pruning / eval steps move it anywhere from 7 to
// 10 for the old middlegame FEN, so these tests pin the RULE, not one
// tree. A cheap dead-drawn ending (opposite bishops, every root move
// scores the same) is used; its plateau depth P is measured from the
// ungated stop and the other searches are checked against it. Searches
// are deterministic (fresh engine, single thread), so iterative
// deepening up to P is identical whatever maximum depth is requested.
const RULE_FEN = "8/2b5/4k3/8/8/3BK3/8/8 w - - 0 1";
const PLATEAU_MIN_DEPTH = 7;
const PLATEAU_SEARCH_MAX = 12;

const ruleSearch = (maxDepth, extra) => createEngineCore(RULE_FEN).search.bestMove(maxDepth, {
    quiet: true,
    rootPlateauEarlyStop: true,
    ...extra
});

const plateauDepth = () => {
    const r = ruleSearch(PLATEAU_SEARCH_MAX, { deadlineMs: performance.now() + 120000 });
    assert.equal(r.stopReason, "plateau");
    assert.ok(r.depth >= PLATEAU_MIN_DEPTH && r.depth < PLATEAU_SEARCH_MAX, "depth " + r.depth);
    return r;
};

test("without a gate the old depth-7 plateau stop is unchanged", () => {

    const r = plateauDepth();
    assert.match(r.uci, /^[a-h][1-8][a-h][1-8][qrbn]?$/);

});

test("a satisfied gate stops exactly like the old rule", () => {

    const old = plateauDepth();
    const gated = ruleSearch(PLATEAU_SEARCH_MAX, {
        deadlineMs: performance.now() + 120000,
        plateauGate: { minStopMs: 0, scoreBandCp: 100000 }
    });

    assert.equal(gated.stopReason, "plateau");
    assert.equal(gated.depth, old.depth);
    assert.equal(gated.uci, old.uci);

});

test("an unmet gate minimum defers the plateau stop", () => {

    const p = plateauDepth().depth;
    const r = ruleSearch(p + 1, {
        deadlineMs: performance.now() + 120000,
        plateauGate: { minStopMs: performance.now() + 120000, scoreBandCp: 100000 }
    });

    assert.equal(r.depth, p + 1);
    assert.equal(r.stopReason, "depth");
    assert.ok(r.plateauDeferred >= 1);

});

test("the gate minimum never extends past the soft limit", () => {

    const now = performance.now();

    const r = createEngineCore(PLATEAU_FEN).search.bestMove(8, {
        quiet: true,
        deadlineMs: now + 120000,
        softDeadlineMs: now,
        rootPlateauEarlyStop: true,
        plateauGate: { minStopMs: now + 120000, scoreBandCp: 100000 }
    });

    // soft limit already passed: no iteration after depth 1 starts.
    assert.equal(r.depth, 1);
    assert.equal(r.stopReason, "soft");

});

test("telemetry is off by default and prints one info string when enabled", () => {

    const s = new UciSession();
    const quiet = fn => { const l = console.log; console.log = () => {}; try { return fn(); } finally { console.log = l; } };

    quiet(() => s.handleCommand("position startpos"));
    const plain = quiet(() => s.handleCommand("go depth 2"));
    assert.ok(!plain.some(l => l.startsWith("info string time")));

    quiet(() => s.handleCommand("setoption name Telemetry value true"));
    const tel = quiet(() => s.handleCommand("go depth 2"));
    const line = tel.find(l => l.startsWith("info string time"));
    assert.ok(line);
    assert.match(line, /mode depth .* depth 2 aborted none stop depth gate off/);
    assert.ok(tel.at(-1).startsWith("bestmove "));

});
