// C2: numeric-only evaluation and incremental piece-square sums must be
// exactly equivalent to the reference (object-building, per-piece loop)
// evaluation on a large random position set, and make/undo must restore
// hash, material and running sums exactly.

import test from "node:test";
import assert from "node:assert/strict";

import Board from "../js/core/board.js";
import FEN from "../js/core/fen.js";
import MoveGenerator from "../js/engine/movegen.js";
import LegalMoveGenerator from "../js/engine/legalmovegen.js";
import Zobrist from "../js/engine/zobrist.js";
import Evaluation from "../js/engine/evaluation.js";
import { taperSym } from "../js/engine/pst.js";

const START_FENS = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    "8/8/4k3/3p4/3P4/4K3/8/8 w - - 0 1",
    "4k3/8/8/8/8/8/4P3/4K2R w K - 0 1"
];

function makeRng(seed) {
    let s = seed >>> 0;
    return () => {
        s = (s + 0x6D2B79F5) >>> 0;
        let t = s;
        t = Math.imul(t ^ (t >>> 15), t | 1);
        t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}

function createEngine(fen) {
    const board = new Board();
    const zobrist = new Zobrist();
    zobrist.initialize();
    board.attachZobrist(zobrist);
    FEN.import(board, fen);
    const legal = new LegalMoveGenerator(board, new MoveGenerator(board));
    const evaluation = new Evaluation(board);
    return { board, legal, evaluation };
}

function snapshot(board) {
    return [
        board.hashLo, board.hashHi,
        board.whiteMaterial, board.blackMaterial,
        board.psqMG, board.psqEG, board.phaseUnits
    ].join(",");
}

function checkNode(engine, stats) {
    const { board, evaluation } = engine;

    const incMG = board.psqMG;
    const incEG = board.psqEG;
    // Saved BEFORE recomputePsq(), which rewrites phaseUnits too
    // (Codex review 2026-12-10: the phase check examined repaired state).
    const incPhase = board.phaseUnits;
    board.recomputePsq();
    assert.equal(incMG, board.psqMG, "incremental psqMG drifted");
    assert.equal(incEG, board.psqEG, "incremental psqEG drifted");
    assert.equal(incPhase, board.phaseUnits, "incremental phaseUnits drifted");

    assert.equal(evaluation.gamePhase(), evaluation.gamePhaseFromLists(), "incremental phase drifted");

    const fast = evaluation.evaluateTotal();
    const full = evaluation.evaluate().total;
    assert.equal(fast, full, "evaluateTotal != evaluate().total");

    assert.equal(
        evaluation.evaluatePieceSquares(),
        taperSym(board.psqMG, board.psqEG, evaluation.gamePhaseFromLists()),
        "PST != sum-then-taper of recomputed sums"
    );

    stats.positions++;
}

test("numeric-only eval, incremental PST and make/undo match recomputation on random positions", () => {


    const rng = makeRng(20261208);
    const stats = { positions: 0 };

    for (const fen of START_FENS) {

        const walks = Number(process.env.COACH_EQ_WALKS || 40);
        for (let walk = 0; walk < walks; walk++) {

            const engine = createEngine(fen);
            const { board, legal } = engine;
            const rootSnap = snapshot(board);
            const rootEval = engine.evaluation.evaluateTotal();
            const snaps = [];
            const plies = 20 + Math.floor(rng() * 80);

            checkNode(engine, stats);

            for (let ply = 0; ply < plies; ply++) {

                // Occasionally step back to exercise undo mid-walk.
                if (snaps.length > 0 && rng() < 0.15) {
                    board.undoMove();
                    assert.equal(snapshot(board), snaps.pop(), "undo did not restore state");
                    checkNode(engine, stats);
                    continue;
                }

                const moves = legal.generateMoves();
                if (moves.length === 0) break;

                snaps.push(snapshot(board));
                board.makeMove(moves[Math.floor(rng() * moves.length)]);
                checkNode(engine, stats);
            }

            while (snaps.length > 0) {
                board.undoMove();
                assert.equal(snapshot(board), snaps.pop(), "undo did not restore state");
            }

            assert.equal(snapshot(board), rootSnap, "full unwind did not restore root");
            assert.equal(engine.evaluation.evaluateTotal(), rootEval, "root eval changed after unwind");
        }
    }

    assert.ok(stats.positions >= 15000, `only ${stats.positions} positions checked`);
    console.log(`incremental_eval: ${stats.positions} positions checked`);
});
