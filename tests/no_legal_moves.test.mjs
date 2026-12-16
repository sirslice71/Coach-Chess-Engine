// Search on a position with no legal moves (checkmate / stalemate) must not throw.
// Before the fix, searchRoot() pushed result.bestMove.toString() with a null best
// move and threw a TypeError (seen in self-play at a mated position).
import test from "node:test";
import assert from "node:assert/strict";
import { createEngineCore } from "../js/uci/uciengine.js";

const quiet = () => { const l = console.log, t = console.table; console.log = () => {}; console.table = () => {}; return () => { console.log = l; console.table = t; }; };

test("bestMove on a checkmated side returns no move and a mated score", () => {
    const restore = quiet();
    try {
        const core = createEngineCore("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3");
        for (const opts of [{ quiet: true }, {}]) {
            const r = core.search.bestMove(5, opts);
            assert.equal(r.move, null);
            assert.equal(r.uci, null);
            assert.deepEqual(r.pv, []);
            assert.equal(r.stopReason, "nomoves");
            assert.ok(Number(r.evaluation) < -100, "white is mated -> very negative white-relative score");
        }
    } finally { restore(); }
});

test("bestMove on a stalemated side returns no move and score 0", () => {
    const restore = quiet();
    try {
        const core = createEngineCore("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
        const r = core.search.bestMove(5, { quiet: true });
        assert.equal(r.move, null);
        assert.equal(Number(r.evaluation), 0);
    } finally { restore(); }
});

test("black mated: white-relative score is very positive", () => {
    const restore = quiet();
    try {
        const core = createEngineCore("rnbqkbnr/ppppp2p/5p2/6pQ/4P3/8/PPPP1PPP/RNB1KBNR b KQkq - 1 3");
        const r = core.search.bestMove(4, { quiet: true });
        assert.equal(r.move, null);
        assert.ok(Number(r.evaluation) > 100);
    } finally { restore(); }
});

test("analyze on a mated position returns no root moves", () => {
    const restore = quiet();
    try {
        const core = createEngineCore("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
        assert.deepEqual(core.search.analyze(3), []);
    } finally { restore(); }
});
