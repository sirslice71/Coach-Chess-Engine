// castlefix: a castled-type king displaced on its own wing (Kh1, or dragged to f2
// by a sacrifice) is not scored as "castling aborted"; real king walks still are.
import test from "node:test";
import assert from "node:assert/strict";
import Board from "../js/core/board.js";
import FEN from "../js/core/fen.js";
import Zobrist from "../js/engine/zobrist.js";
import Evaluation from "../js/engine/evaluation.js";
import { Eval } from "../js/engine/evalconstants.js";

function ev(fen) {
    const b = new Board(); const z = new Zobrist(); z.initialize(); b.attachZobrist(z); FEN.import(b, fen);
    return new Evaluation(b);
}
function flip(fen) {
    const [pos, stm, castle, ep, ...rest] = fen.split(" ");
    const rows = pos.split("/").reverse().map(r => [...r].map(c => c === c.toUpperCase() ? c.toLowerCase() : c.toUpperCase()).join(""));
    const c2 = castle === "-" ? "-" : [...castle].map(c => c === c.toUpperCase() ? c.toLowerCase() : c.toUpperCase()).sort((a, b) => (a < "a") === (b < "a") ? a.localeCompare(b) : (a < "a" ? -1 : 1)).join("");
    const ep2 = ep === "-" ? "-" : ep[0] + (9 - Number(ep[1]));
    return [rows.join("/"), stm === "w" ? "b" : "w", c2, ep2, ...rest].join(" ");
}
const withFix = (on, fn) => { const o = Evaluation.CASTLE_HISTORY_FIX; Evaluation.CASTLE_HISTORY_FIX = on; try { return fn(); } finally { Evaluation.CASTLE_HISTORY_FIX = o; } };

// 4AekCpj8 after 8...Nxf2 9.Rxf2 Bxf2+ 10.Kxf2 (White king dragged to f2, h1 rook gone).
const SAC = "r2qk2r/ppp2ppp/2p1b3/4p3/4P3/3P1N1P/PPPN1KP1/R1BQ4 b kq - 0 10";
// Castled king stepped to h1 (rook on f1).
const KH1 = "r1bq1rk1/pppp1ppp/2n2n2/2b1p3/2B1P3/3P1N2/PPP2PPP/RNBQ1R1K b - - 0 6";
// King walk: White king to f1 with the h1 rook still at home (no castling).
const WALK = "r1bqk2r/pppp1ppp/2n2n2/2b1p3/2B1P3/3P1N2/PPP2PPP/RNBQ1K1R b kq - 0 6";
// rV9AUsLH-style: Black king d8 with the a8 rook still in the corner.
const KD8 = "r1bk2nr/pppp1ppp/2n5/1N6/4q3/2P5/P1P1BPPP/R1BQK2R w KQ - 1 9";

test("dragged-to-f2 king no longer counts as castling aborted", () => {
    const e = ev(SAC);
    assert.equal(withFix(false, () => e.castlingAbortedValue(true)), Eval.CASTLING_ABORTED);
    assert.equal(withFix(true, () => e.castlingAbortedValue(true)), Evaluation.CASTLE_FIX_DISPLACED);
    const off = withFix(false, () => e.evaluateCastlingUrgency().castlingHistoricalTotal);
    const on = withFix(true, () => e.evaluateCastlingUrgency().castlingHistoricalTotal);
    assert.ok(on > off, `White-relative history should improve for White: off ${off} on ${on}`);
});

test("castled king on h1 scores as a wing king", () => {
    const e = ev(KH1);
    assert.equal(withFix(true, () => e.castlingAbortedValue(true)), Evaluation.CASTLE_FIX_WING);
    assert.equal(withFix(false, () => e.castlingAbortedValue(true)), Eval.CASTLING_ABORTED);
});

test("king walks with the corner rook at home keep the full aborted penalty", () => {
    for (const [fen, white] of [[WALK, true], [KD8, false]]) {
        const e = ev(fen);
        assert.equal(withFix(true, () => e.castlingAbortedValue(white)), Eval.CASTLING_ABORTED, fen);
    }
});

test("castlefix is colour-symmetric", () => {
    for (const fen of [SAC, KH1, WALK, KD8]) {
        const a = withFix(true, () => ev(fen).evaluateTotal());
        const b = withFix(true, () => ev(flip(fen)).evaluateTotal());
        assert.equal(a, -b, `${fen} total ${a} vs flipped ${b}`);
        const va = withFix(true, () => ev(fen).castlingAbortedValue(true));
        const vb = withFix(true, () => ev(flip(fen)).castlingAbortedValue(false));
        assert.equal(va, vb, fen);
    }
});

test("toggle off restores the old score on non-trigger positions", () => {
    for (const fen of [WALK, KD8, "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3"]) {
        const e = ev(fen);
        assert.equal(withFix(true, () => e.evaluateTotal()), withFix(false, () => e.evaluateTotal()), fen);
    }
});
