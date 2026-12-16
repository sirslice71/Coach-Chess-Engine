// Mate-aware root tie verification (Codex MDP review, 2026-12-10).
// verifyRootTie() used a 10-point tolerance plus a move-style preference
// (promotion > capture > king > piece > pawn). Mate scores count plies, so
// that let it swap a longer defence for a faster mate against us, or a
// faster mate for us for a slower one. COACH_MATE_TIE=0 restores the old
// comparison (these tests then fail, as intended).
import test from "node:test";
import assert from "node:assert/strict";

import Board from "../js/core/board.js";
import FEN from "../js/core/fen.js";
import MoveGenerator from "../js/engine/movegen.js";
import LegalMoveGenerator from "../js/engine/legalmovegen.js";
import Zobrist from "../js/engine/zobrist.js";
import Evaluation from "../js/engine/evaluation.js";
import Search from "../js/engine/search.js";
import { SearchConstants } from "../js/engine/searchconstants.js";
import { moveToUci } from "../js/uci/uciengine.js";

const MATE = SearchConstants.MATE;

function createSearch(fen) {
    const board = new Board();
    const zobrist = new Zobrist();
    zobrist.initialize();
    board.attachZobrist(zobrist);
    FEN.import(board, fen);
    const moveGenerator = new MoveGenerator(board);
    const legalMoveGenerator = new LegalMoveGenerator(board, moveGenerator);
    return new Search(board, legalMoveGenerator, new Evaluation(board));
}

function legalByUci(search, uci) {
    const move = search.legalMoveGenerator
        ? search.legalMoveGenerator.generateMoves().find(m => moveToUci(m) === uci)
        : null;
    assert.ok(move, `move ${uci} must be legal`);
    return move;
}

// Run verifyRootTie with scripted child scores (root-relative), so the
// comparison logic is tested without any search or clock dependence.
// rows: [[uci, rootScore], ...] in the order they are verified; the first
// row is the current best move.
function verifyScripted(fen, rows) {
    const search = createSearch(fen);
    const moves = rows.map(([uci]) => legalByUci(search, uci));
    const scripted = new Map(rows.map(([uci, s]) => [uci, s]));
    let current = null;
    const makeMove = search.board.makeMove.bind(search.board);
    search.board.makeMove = move => { current = moveToUci(move); return makeMove(move); };
    search.negamax = () => -scripted.get(current);
    const tieScore = rows[0][1];
    const result = {
        bestMove: moves[0],
        bestScore: tieScore,
        depth: 8,
        rootMoves: moves.map(move => ({ move, score: tieScore, bound: "upper" }))
    };
    const out = search.verifyRootTie(8, result);
    return { move: moveToUci(out.bestMove), score: out.bestScore };
}

// --- Scripted comparison tests (both colours, losing and winning) ---------

test("losing: a king move that is mated sooner does not replace a longer defence (White)", () => {
    // pawn move h4h5: mated in 3 (-MATE+6); king move h3g4: mated in 2 (-MATE+4)
    const r = verifyScripted("8/5pp1/7p/4r3/7P/2k4K/3p1q2/3B4 w - - 2 69",
        [["h4h5", -MATE + 6], ["h3g4", -MATE + 4]]);
    assert.equal(r.move, "h4h5");
    assert.equal(r.score, -MATE + 6);
});

test("losing: a king move that is mated sooner does not replace a longer defence (Black)", () => {
    const r = verifyScripted("3b4/3P1Q2/2K4k/7p/4R3/7P/5PP1/8 b - - 2 69",
        [["h5h4", -MATE + 6], ["h6g5", -MATE + 4]]);
    assert.equal(r.move, "h5h4");
    assert.equal(r.score, -MATE + 6);
});

test("winning: a slower mate by a preferred king move does not replace a faster mate (White)", () => {
    // pawn move h4h5 mates in 2 (MATE-3); king move h3g4 mates in 3 (MATE-5)
    const r = verifyScripted("8/5pp1/7p/4r3/7P/2k4K/3p1q2/3B4 w - - 2 69",
        [["h4h5", MATE - 3], ["h3g4", MATE - 5]]);
    assert.equal(r.move, "h4h5");
    assert.equal(r.score, MATE - 3);
});

test("winning: a slower mate by a preferred king move does not replace a faster mate (Black)", () => {
    const r = verifyScripted("3b4/3P1Q2/2K4k/7p/4R3/7P/5PP1/8 b - - 2 69",
        [["h5h4", MATE - 3], ["h6g5", MATE - 5]]);
    assert.equal(r.move, "h5h4");
    assert.equal(r.score, MATE - 3);
});

test("non-mate scores keep the 10-point style tolerance", () => {
    // king move 4cp worse still wins the tie on preference (unchanged behaviour)
    const r = verifyScripted("8/5pp1/7p/4r3/7P/2k4K/3p1q2/3B4 w - - 2 69",
        [["h4h5", -1500], ["h3g4", -1504]]);
    assert.equal(r.move, "h3g4");
});

test("an equal mate score still breaks ties on preference", () => {
    const r = verifyScripted("8/5pp1/7p/4r3/7P/2k4K/3p1q2/3B4 w - - 2 69",
        [["h4h5", -MATE + 6], ["h3g4", -MATE + 6]]);
    assert.equal(r.move, "h3g4");
});

// --- Real-search sentinels from Craig's PC match (Codex MDP_FINDINGS.md) ---
// Fixed depth 6, no clock: deterministic. Old verifier picked the king move
// that allows a faster forced mate (Stockfish 19 agrees).

test("sentinel A (PGN 1161 move 69): does not pick h3g4, mated sooner", () => {
    const search = createSearch("8/5pp1/7p/4r3/7P/2k4K/3p1q2/3B4 w - - 2 69");
    const move = moveToUci(search.bestMove(6, { quiet: true }).move);
    assert.notEqual(move, "h3g4");
});

test("sentinel B (PGN 1105 move 53): does not pick d6e7, mated sooner", () => {
    const search = createSearch("8/6pk/3K1p1P/8/4b3/7P/3prP1R/2r5 w - - 0 53");
    const move = moveToUci(search.bestMove(6, { quiet: true }).move);
    assert.notEqual(move, "d6e7");
});

// Colour-mirrored versions. Search is not perfectly colour-symmetric, so the
// old verifier does not reproduce the bug here; these guard the Black side.
test("sentinel A mirrored (Black): does not pick h6g5", () => {
    const search = createSearch("3b4/3P1Q2/2K4k/7p/4R3/7P/5PP1/8 b - - 2 69");
    const move = moveToUci(search.bestMove(6, { quiet: true }).move);
    assert.notEqual(move, "h6g5");
});

test("sentinel B mirrored (Black): does not pick d3e2", () => {
    const search = createSearch("2R5/3PRp1r/7p/4B3/8/3k1P1p/6PK/8 b - - 0 53");
    const move = moveToUci(search.bestMove(6, { quiet: true }).move);
    assert.notEqual(move, "d3e2");
});
