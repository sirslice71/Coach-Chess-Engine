//======================================================
// soft_iteration_pct.test.mjs -- SoftIterationPct (Craig 2026-12-14):
// the Q5 soft iteration limit (no new iteration after this share of
// the clock-mode budget) as a UCI setting. Default 55 must reproduce
// the old constant exactly.
//======================================================

import test from "node:test";
import assert from "node:assert/strict";

import {
    UCI_SOFT_ITERATION_FRACTION,
    SOFT_ITERATION_PCT_DEFAULT,
    SOFT_ITERATION_PCT_MIN,
    SOFT_ITERATION_PCT_MAX,
    PLATEAU_GATE_MIN_FRACTION,
    clampSoftIterationPct,
    softIterationFraction,
    UciSession
} from "../js/uci/uciengine.js";

const quiet = fn => { const l = console.log; console.log = () => {}; try { return fn(); } finally { console.log = l; } };

const FEN = "r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N1PN2/PP2BPPP/R2QKB1R w KQ - 0 12";

function timing(pct) {
    const s = new UciSession();
    quiet(() => s.handleCommand("setoption name Telemetry value true"));
    if (pct !== null) {
        assert.deepEqual(quiet(() => s.handleCommand("setoption name SoftIterationPct value " + pct)), []);
    }
    quiet(() => s.handleCommand("position fen " + FEN));
    const out = quiet(() => s.handleCommand("go wtime 20000 btime 20000 winc 200 binc 200"));
    assert.ok(out.at(-1).startsWith("bestmove "));
    const line = out.find(l => l.startsWith("info string time"));
    return {
        alloc: Number(/alloc (\d+)/.exec(line)[1]),
        soft: Number(/soft (\d+)/.exec(line)[1])
    };
}

test("default 55 uses the exact historical constant", () => {
    assert.equal(SOFT_ITERATION_PCT_DEFAULT, 55);
    assert.equal(UCI_SOFT_ITERATION_FRACTION, 0.55);
    assert.equal(softIterationFraction(55), UCI_SOFT_ITERATION_FRACTION);
    for (const ms of [1, 999, 4805, 6317, 11490, 123457]) {
        assert.equal(ms * softIterationFraction(55), ms * 0.55);
    }
});

test("clamp and parse", () => {
    assert.equal(SOFT_ITERATION_PCT_MIN, 45);
    assert.equal(SOFT_ITERATION_PCT_MAX, 90);
    assert.equal(clampSoftIterationPct("65"), 65);
    assert.equal(clampSoftIterationPct(10), 45);
    assert.equal(clampSoftIterationPct(500), 90);
    assert.equal(clampSoftIterationPct("nope"), null);
    assert.equal(softIterationFraction(65), 0.65);
    // plateau gate minimum stop stays below the soft limit everywhere
    assert.ok(PLATEAU_GATE_MIN_FRACTION < SOFT_ITERATION_PCT_MIN / 100);
});

test("uci option listed, setoption accepted / rejected", () => {
    const s = new UciSession();
    const uci = quiet(() => s.handleCommand("uci"));
    assert.ok(uci.includes("option name SoftIterationPct type spin default 55 min 45 max 90"));
    const bad = quiet(() => s.handleCommand("setoption name SoftIterationPct value nope"));
    assert.match(bad[0], /SoftIterationPct rejected/);
});

test("soft limit = pct of the clock-mode budget; allocation unchanged", () => {
    const d = timing(null);
    const t55 = timing(55);
    const t65 = timing(65);
    assert.equal(t55.alloc, d.alloc);
    assert.equal(t65.alloc, d.alloc);
    assert.equal(t55.soft, d.soft);
    const budget = d.alloc - 5;
    assert.ok(Math.abs(t55.soft - budget * 0.55) <= 1, JSON.stringify(t55));
    assert.ok(Math.abs(t65.soft - budget * 0.65) <= 1, JSON.stringify(t65));
});
