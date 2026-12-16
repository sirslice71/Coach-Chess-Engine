import test from "node:test";
import assert from "node:assert/strict";

import Board from "../js/core/board.js";
import FEN from "../js/core/fen.js";
import Zobrist from "../js/engine/zobrist.js";
import Evaluation from "../js/engine/evaluation.js";

// minorimb: tapered "two minors for a rook" material correction.

function evalOf(fen) {
    const board = new Board();
    const zobrist = new Zobrist();
    zobrist.initialize();
    board.attachZobrist(zobrist);
    FEN.import(board, fen);
    return new Evaluation(board);
}

// Colour-flip a FEN: swap colours and mirror ranks.
function flipFen(fen) {
    const [placement, side, castling, ep, ...rest] = fen.split(" ");
    const rows = placement.split("/").reverse().map(row =>
        [...row].map(ch => (/[a-z]/.test(ch) ? ch.toUpperCase() :
            /[A-Z]/.test(ch) ? ch.toLowerCase() : ch)).join(""));
    const cast = castling === "-" ? "-" :
        [...castling].map(ch => ch === ch.toUpperCase() ? ch.toLowerCase() : ch.toUpperCase())
            .sort((a, b) => "KQkq".indexOf(a) - "KQkq".indexOf(b)).join("");
    const epf = ep === "-" ? "-" : ep[0] + (ep[1] === "3" ? "6" : "3");
    return [rows.join("/"), side === "w" ? "b" : "w", cast, epf, ...rest].join(" ");
}

function withToggles(imb, pawns, fn) {
    const a = Evaluation.MINOR_IMBALANCE;
    const b = Evaluation.MINOR_FOR_PAWNS;
    Evaluation.MINOR_IMBALANCE = imb;
    if (b !== undefined) Evaluation.MINOR_FOR_PAWNS = pawns;
    try { return fn(); } finally {
        Evaluation.MINOR_IMBALANCE = a;
        if (b !== undefined) Evaluation.MINOR_FOR_PAWNS = b;
    }
}

// After Bxf7+ Rxf7 Nxf7 Kxf7 style trade: White has R+P for B+N,
// full middlegame (queens and most pieces on).
const SAC_MG = "r1bq4/ppp2kpp/2np1n2/2b1p3/4P3/2PP4/PP3PPP/RNBQR1K1 w - - 0 10";
// Same imbalance in a bare endgame: R + pawns v N + B + pawns.
const SAC_EG = "8/5kpp/2n5/2b5/8/8/5PPP/4R1K1 w - - 0 40";
// No imbalance.
const LEVEL = "r1bqk2r/pppp1ppp/2n2n2/2b1p3/2B1P3/3P1N2/PPP2PPP/RNBQK2R w KQkq - 0 5";

test("two minors for a rook: giver penalised by about MG value in the middlegame", () => {
    const e = evalOf(SAC_MG);
    const on = withToggles(true, false, () => e.material());
    const off = withToggles(false, false, () => e.material());
    const pen = off - on;
    assert.ok(pen > 0, `White gave the minors, expected penalty, got ${pen}`);
    const phase = e.gamePhase();
    const expected = Math.round((Evaluation.MINOR_IMB_MG * phase +
        Evaluation.MINOR_IMB_EG * (24 - phase)) / 24);
    assert.equal(pen, expected);
    assert.equal(withToggles(true, false, () => e.minorImbalance()), -expected);
});

test("penalty fades toward the endgame", () => {
    const mg = evalOf(SAC_MG);
    const eg = evalOf(SAC_EG);
    const pMg = -withToggles(true, false, () => mg.minorImbalance());
    const pEg = -withToggles(true, false, () => eg.minorImbalance());
    assert.ok(pMg > pEg, `mg ${pMg} should exceed eg ${pEg}`);
    assert.ok(pEg >= 0);
});

test("colour-flip symmetry: mirrored imbalance scores the exact negative", () => {
    for (const fen of [SAC_MG, SAC_EG, LEVEL,
        "1rr3k1/ppp2ppp/2nq4/3p4/3P2b1/P1P5/2P1P1BP/1RBQ1RK1 w - - 0 16",
        "r2qk2r/ppp2ppp/2p1b3/4p3/4P3/3P1N1P/PPPN1KP1/R1BQ4 b kq - 0 10"]) {
        const a = evalOf(fen), b = evalOf(flipFen(fen));
        withToggles(true, true, () => {
            assert.ok(a.material() + b.material() === 0, fen);
            assert.ok(a.evaluateTotal() + b.evaluateTotal() === 0,
                `${fen}: ${a.evaluateTotal()} vs ${b.evaluateTotal()}`);
        });
    }
});

test("no imbalance: term is zero; toggle off restores plain material", () => {
    const e = evalOf(LEVEL);
    assert.equal(withToggles(true, true, () => e.minorImbalance()), 0);
    for (const fen of [SAC_MG, SAC_EG, LEVEL]) {
        const x = evalOf(fen);
        assert.equal(withToggles(false, false, () => x.material()),
            x.board.whiteMaterial - x.board.blackMaterial);
    }
});

test("evaluate().total and evaluateTotal() agree with the term on", () => {
    for (const fen of [SAC_MG, SAC_EG, LEVEL]) {
        const e = evalOf(fen);
        withToggles(true, true, () => assert.equal(e.evaluate().total, e.evaluateTotal(), fen));
    }
});

// ---- Part 2: minor for <= 2 pawns (COACH_MINOR_FOR_PAWNS) ----

// Lichess Op4crOLS (Coach Black v sunfish_rs_v2), before 14...Nxg4:
// 14...Nxg4 15.fxg4 Bxg4 gives a knight for two pawns (SF d20: Bg6 -0.63,
// Nxg4 -5.45, Black POV).
const OP4 = "1rr3k1/ppp2ppp/2nqpn2/3p3b/3P2PN/P1P2P2/2P1P1BP/1RBQ1RK1 b - - 0 14";
// Lichess 4AekCpj8 (Coach Black v Angela_eng), after 8.h3: 8...Nxf2 9.Rxf2
// Bxf2+ 10.Kxf2 gives N+B for R+P against the castled king (SF d20: h5 -1.05,
// Nxf2 -2.64, Black POV).
const AEK = "r2qk2r/ppp2ppp/2p1b3/2b1p3/4P1n1/3P1N1P/PPPN1PP1/R1BQ1RK1 b kq - 0 8";

async function lineEval(fen, uciMoves, imb, pawns) {
    const { createEngineCore, applyUciMove } = await import("../js/uci/uciengine.js");
    const core = createEngineCore(fen);
    for (const u of uciMoves) applyUciMove(core, u);
    return withToggles(imb, pawns, () => core.search.evaluation.evaluateTotal());
}

test("minor for two pawns: Black's Nxg4 fxg4 Bxg4 line is penalised (Op4crOLS)", async () => {
    const line = ["f6g4", "f3g4", "h5g4"];
    const off = await lineEval(OP4, line, false, false);
    const on = await lineEval(OP4, line, false, true);
    // White-relative: Black gave the knight, so the score moves toward White.
    assert.ok(on - off >= 50, `expected >= 50cp toward White, got ${on - off}`);
    // and the quiet alternative is unaffected
    assert.equal(await lineEval(OP4, ["h5g6"], false, true), await lineEval(OP4, ["h5g6"], false, false));
});

test("minor for pawns does not fire without queens or for a full piece down", () => {
    // queens off: N v 2P
    const noQ = evalOf("6k1/5ppp/8/8/8/8/7P/2N3K1 b - - 0 30");
    assert.equal(withToggles(false, true, () => noQ.minorImbalance()), 0);
    // piece for nothing (pawns level)
    const down = evalOf("r1bqk2r/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 0 5");
    assert.equal(withToggles(false, true, () => down.minorImbalance()), 0);
});

test("two minors for a rook: Nxf2 Rxf2 Bxf2+ Kxf2 line is penalised (4AekCpj8)", async () => {
    const line = ["g4f2", "f1f2", "c5f2", "g1f2"];
    const off = await lineEval(AEK, line, false, false);
    const on = await lineEval(AEK, line, true, false);
    assert.ok(on - off >= 100, `expected >= 100cp toward White, got ${on - off}`);
    // With the term on, the sac line scores worse for Black than the quiet h5.
    const h5 = await lineEval(AEK, ["h7h5"], true, true);
    assert.ok(await lineEval(AEK, line, true, true) > h5);
});

test("Op4crOLS: depth-8 search with the fix does not play the knight-for-pawns sac", async () => {
    const { createEngineCore, moveToUci } = await import("../js/uci/uciengine.js");
    const TT = (await import("../js/engine/transpositiontable.js")).default;
    const core = createEngineCore(OP4);
    core.search.tt = new TT(16);
    const quiet = console.log; console.log = () => {};
    let best;
    try {
        best = withToggles(true, true, () => moveToUci(core.search.bestMove(8, { quiet: true }).move));
    } finally { console.log = quiet; }
    assert.ok(!["f6g4", "h5g4"].includes(best), `played ${best}`);
});

// Lichess I8WEugQ1 (Coach Black v TheChessblazer), before 9...Ng4: SF d18
// Nxe4 -1.16, Ng4 -6.01 (Black POV); Ng4 starts the Nxd4 / Bxh2+ sac chain.
const I8W = "r1b2rk1/ppppqppp/2nb1n2/8/3PP3/3B1N2/PP3PPP/RNBQ1RK1 b - - 0 9";

test("minor for pawns: 9...Ng4 10.Nc3 Nxd4 11.Nxd4 line is penalised (I8WEugQ1)", async () => {
    const line = ["f6g4", "b1c3", "c6d4", "f3d4"];
    const off = await lineEval(I8W, line, false, false);
    const on = await lineEval(I8W, line, false, true);
    assert.ok(on - off >= 50, `expected >= 50cp toward White, got ${on - off}`);
});
