//======================================================
// plateau_gate_scaled.test.mjs -- PlateauGateMode (Craig 2026-12-14):
// the plateau gate's clock threshold can scale with the game's
// starting clock. Fixed must reproduce the old 90s rule; Scaled is the default since 2026-12-15
// exactly; Scaled may only switch the gate on in MORE cases.
//======================================================

import test from "node:test";
import assert from "node:assert/strict";

import {
    PLATEAU_GATE_MIN_CLOCK_MS,
    plateauGateFor,
    plateauGateMinClockMs,
    parsePlateauGateMode,
    UciSession
} from "../js/uci/uciengine.js";

const quiet = fn => { const l = console.log; console.log = () => {}; try { return fn(); } finally { console.log = l; } };

test("Fixed mode threshold is exactly the old 90s for every start clock", () => {
    for (const start of [0, 30000, 60000, 120000, 180000, 300000, 900000]) {
        assert.equal(plateauGateMinClockMs({ startClockMs: start }), PLATEAU_GATE_MIN_CLOCK_MS);
        assert.equal(plateauGateMinClockMs({ mode: "fixed", startClockMs: start }), 90000);
    }
});

test("Fixed mode gate objects equal the pre-change function for a grid of clocks", () => {
    for (const remainingTime of [0, 5000, 30000, 47999, 48000, 89999, 90000, 150000]) {
        for (const increment of [0, 1000, 2000]) {
            const a = plateauGateFor({ remainingTime, increment, budgetMs: 4000, searchStartMs: 1000 });
            const b = plateauGateFor({ remainingTime, increment, budgetMs: 4000, searchStartMs: 1000,
                minClockMs: plateauGateMinClockMs({ mode: "fixed", startClockMs: 120000 }) });
            assert.deepEqual(a, b);
            assert.equal(a !== null, remainingTime >= 90000 && increment > 0);
        }
    }
});

test("Scaled threshold: min(90s, max(floor, pct of start))", () => {
    const f = s => plateauGateMinClockMs({ mode: "scaled", startClockMs: s });
    assert.equal(f(60000), 30000);
    assert.equal(f(120000), 48000);
    assert.equal(f(180000), 72000);
    assert.equal(f(225000), 90000);
    assert.equal(f(600000), 90000);
    assert.equal(plateauGateMinClockMs({ mode: "scaled", startClockMs: 120000, scalePct: 25, floorSec: 20 }), 30000);
    for (const s of [0, 1000, 60000, 120000, 1e7]) {
        assert.ok(f(s) <= PLATEAU_GATE_MIN_CLOCK_MS);
    }
});

test("mode parsing", () => {
    assert.equal(parsePlateauGateMode("Scaled"), "scaled");
    assert.equal(parsePlateauGateMode("fixed"), "fixed");
    assert.equal(parsePlateauGateMode("nope"), null);
});

function gateLine(setup, goLines) {
    const s = new UciSession();
    quiet(() => s.handleCommand("setoption name Telemetry value true"));
    for (const c of setup) {
        assert.deepEqual(quiet(() => s.handleCommand(c)), []);
    }
    quiet(() => s.handleCommand("ucinewgame"));
    quiet(() => s.handleCommand("position fen r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N1PN2/PP2BPPP/R2QKB1R w KQ - 0 12"));
    let line = null;
    for (const g of goLines) {
        const out = quiet(() => s.handleCommand(g));
        assert.ok(out.at(-1).startsWith("bestmove "));
        line = out.find(l => l.startsWith("info string time"));
    }
    return line;
}

test("UCI: Scaled turns the gate on at 75s in a 2-minute game, Fixed does not", () => {
    const go = ["go wtime 120000 btime 120000 winc 1000 binc 1000", "go wtime 75000 btime 75000 winc 1000 binc 1000"];
    const fixed = gateLine(["setoption name PlateauGateMode value Fixed"], go);
    assert.match(fixed, / gate off /);
    assert.doesNotMatch(fixed, /gatemin/);
    const scaled = gateLine(["setoption name PlateauGateMode value Scaled"], go);
    assert.match(scaled, / gate on /);
    assert.match(scaled, /gatemin 48000/);
    // Below the scaled threshold the gate stays off.
    const low = gateLine(["setoption name PlateauGateMode value Scaled"],
        ["go wtime 120000 btime 120000 winc 1000 binc 1000", "go wtime 40000 btime 40000 winc 1000 binc 1000"]);
    assert.match(low, / gate off /);
});

test("UCI: ucinewgame resets the remembered start clock", () => {
    const s = new UciSession();
    quiet(() => s.handleCommand("setoption name PlateauGateMode value Scaled"));
    s.gameStartClockMs = 300000;
    quiet(() => s.handleCommand("ucinewgame"));
    assert.equal(s.gameStartClockMs, 0);
});

test("UCI advertises the options; bad values are rejected", () => {
    const s = new UciSession();
    const uci = quiet(() => s.handleCommand("uci"));
    assert.ok(uci.includes("option name PlateauGateMode type combo default Scaled var Fixed var Scaled"));
    assert.ok(uci.includes("option name PlateauGateScalePct type spin default 40 min 10 max 75"));
    assert.ok(uci.includes("option name PlateauGateFloorSec type spin default 30 min 5 max 90"));
    assert.ok(uci.indexOf("uciok") > uci.indexOf("option name PlateauGateFloorSec type spin default 30 min 5 max 90"));
    assert.match(quiet(() => s.handleCommand("setoption name PlateauGateMode value maybe"))[0], /rejected/);
    assert.match(quiet(() => s.handleCommand("setoption name PlateauGateScalePct value x"))[0], /rejected/);
    assert.deepEqual(quiet(() => s.handleCommand("setoption name PlateauGateScalePct value 500")), []);
    assert.equal(s.plateauGateScalePct, 75);
});
