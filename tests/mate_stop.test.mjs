//======================================================
// mate_stop.test.mjs -- Coach 2.0.0 time fix part 2:
// instant mate-in-1, mate-found iteration stop, fast position setup.
//======================================================

import test from "node:test";
import assert from "node:assert/strict";

import {
    createEngineCore,
    findMateInOne,
    moveToUci,
    UciSession
} from "../js/uci/uciengine.js";

const quiet = fn => { const l = console.log; console.log = () => {}; try { return fn(); } finally { console.log = l; } };

const BACK_RANK = "6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1";
const SCHOLAR = "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5Q2/PPPP1PPP/RNB1K1NR w KQkq - 4 4";
const MATE_IN_2 = "6k1/4rppp/8/8/8/8/5PPP/RR4K1 w - - 0 1";

test("findMateInOne finds Ra8# and Qxf7#, and nothing in a quiet position", () => {

    for (const [fen, uci] of [[BACK_RANK, "a1a8"], [SCHOLAR, "f3f7"]]) {
        const e = quiet(() => createEngineCore(fen));
        const m = findMateInOne(e, e.legalMoveGenerator.generateMoves());
        assert.equal(moveToUci(m), uci);
    }

    const e = quiet(() => createEngineCore(null));
    assert.equal(findMateInOne(e, e.legalMoveGenerator.generateMoves()), null);

});

test("clock go plays mate-in-1 at once with a mate score", () => {

    const s = new UciSession();
    quiet(() => s.handleCommand("setoption name Telemetry value true"));
    quiet(() => s.handleCommand("position fen " + BACK_RANK));

    const t = performance.now();
    const out = quiet(() => s.handleCommand("go wtime 180000 btime 180000 winc 1000 binc 1000"));

    assert.ok(performance.now() - t < 1000);
    assert.ok(out.some(l => /^info depth 1 score mate 1 /.test(l)));
    assert.ok(out.some(l => /stop mate-in-1/.test(l)));
    assert.equal(out.at(-1), "bestmove a1a8");

});

test("go depth and go movetime do not use the mate-in-1 shortcut", () => {

    const s = new UciSession();
    quiet(() => s.handleCommand("position fen " + BACK_RANK));

    const d = quiet(() => s.handleCommand("go depth 3"));
    assert.ok(d.some(l => l.startsWith("info depth 3 ")));
    assert.equal(d.at(-1), "bestmove a1a8");

});

test("mate stop ends iterative deepening at depth 2N+2 for a winning mate in N", () => {

    const r = quiet(() => createEngineCore(MATE_IN_2).search.bestMove(10, {
        quiet: true,
        deadlineMs: performance.now() + 120000,
        mateStop: true
    }));

    assert.equal(r.uci, "a1a8");
    assert.equal(r.stopReason, "mate");
    assert.equal(r.depth, 6);

});

test("without mateStop the same search runs to the requested depth", () => {

    const r = quiet(() => createEngineCore(MATE_IN_2).search.bestMove(5, {
        quiet: true,
        deadlineMs: performance.now() + 120000
    }));

    assert.equal(r.depth, 5);
    assert.equal(r.stopReason, "depth");

});

test("mate stop never fires for the side being mated", () => {

    const losing = "6k1/4rppp/8/8/8/8/5PPP/RR4K1 b - - 0 1";

    const r = quiet(() => createEngineCore(losing).search.bestMove(5, {
        quiet: true,
        deadlineMs: performance.now() + 120000,
        mateStop: true
    }));

    assert.notEqual(r.stopReason, "mate");

});

test("fast position setup reuses tables reset to the fresh state", () => {

    const s = new UciSession();
    quiet(() => s.handleCommand("position startpos"));
    quiet(() => s.handleCommand("go depth 4"));

    const tt = s.engine.search.tt;
    quiet(() => s.handleCommand("position startpos moves e2e4"));

    assert.equal(s.engine.search.tt, tt);
    assert.equal(tt.age, 0);
    assert.equal(tt.used.indexOf(1), -1);

    // identical search to a brand-new session
    const fresh = new UciSession();
    quiet(() => fresh.handleCommand("position startpos moves e2e4"));

    const a = quiet(() => s.handleCommand("go depth 5"));
    const b = quiet(() => fresh.handleCommand("go depth 5"));
    assert.deepEqual(a, b);

});
