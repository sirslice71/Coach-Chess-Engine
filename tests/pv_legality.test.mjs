import test from "node:test";
import assert from "node:assert/strict";

import Board from "../js/core/board.js";
import FEN from "../js/core/fen.js";
import MoveGenerator from "../js/engine/movegen.js";
import LegalMoveGenerator from "../js/engine/legalmovegen.js";
import Zobrist from "../js/engine/zobrist.js";
import Evaluation from "../js/engine/evaluation.js";
import Search from "../js/engine/search.js";

const START_FEN =
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

// The position from Craig's 5+3 cutechess warning family: a rook
// endgame where a5a6 is a real move, used only as a move *source*.
const OTHER_FEN = "8/8/1k6/R7/3K4/8/8/8 w - - 0 1";

function createEngine(fen) {
    const board = new Board();
    const zobrist = new Zobrist();
    zobrist.initialize();
    board.attachZobrist(zobrist);
    FEN.import(board, fen);
    const moveGenerator = new MoveGenerator(board);
    const legalMoveGenerator = new LegalMoveGenerator(board, moveGenerator);
    const evaluation = new Evaluation(board);
    const search = new Search(board, legalMoveGenerator, evaluation);
    return { board, search, legalMoveGenerator };
}

test("buildPV stops at a TT move that is illegal in the walked position", () => {
    const { board, search, legalMoveGenerator } = createEngine(START_FEN);
    const other = createEngine(OTHER_FEN);
    const foreign = other.legalMoveGenerator
        .generateMoves()
        .find((m) => m.toString().startsWith("a5"));
    assert.ok(foreign, "foreign rook move exists in source position");
    const legalHere = legalMoveGenerator.generateMoves().map((m) => m.key);
    assert.ok(!legalHere.includes(foreign.key), "foreign move is illegal at start");

    const histBefore = board.moveHistory.length;
    const hashBefore = board.hashKey;
    search.tt.storeLH(board.hashLo, board.hashHi, 60, 0, 0, foreign);

    const pv = search.buildPV();
    assert.equal(pv.length, 0, "PV must end before the illegal move");
    assert.equal(board.moveHistory.length, histBefore, "board restored");
    assert.equal(board.hashKey, hashBefore, "hash restored");
});

test("buildPV still follows a normal legal line after a real search", () => {
    const { board, search } = createEngine(START_FEN);
    search.bestMove(4);
    const pv = search.buildPV();
    assert.ok(pv.length >= 1, "non-empty PV");
    // Replay the PV on a fresh board: every move must be legal in turn.
    const fresh = createEngine(START_FEN);
    for (const mv of pv) {
        const legal = fresh.legalMoveGenerator.generateMoves();
        const m = legal.find((x) => x.key === mv.key);
        assert.ok(m, `PV move ${mv.toString()} legal in sequence`);
        fresh.board.makeMove(m);
    }
    assert.equal(board.moveHistory.length, 0);
});
