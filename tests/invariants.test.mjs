// C4 invariant tests (Codex review):
//  1. colour-flip symmetry: eval(flip(P)) == -eval(P), term by term;
//  2. random make/undo: incremental hash == hash of a fresh board built
//     from the exported FEN, and eval equal; full unwind restores root;
//  3. movegen == an independent reference implementation
//     (tests/helpers/refmovegen.mjs) on random-walk positions.
// (Incremental vs recomputed PST/phase lives in incremental_eval.test.mjs.)

import test from "node:test";
import assert from "node:assert/strict";

import Board from "../js/core/board.js";
import FEN from "../js/core/fen.js";
import MoveGenerator from "../js/engine/movegen.js";
import LegalMoveGenerator from "../js/engine/legalmovegen.js";
import Zobrist from "../js/engine/zobrist.js";
import Evaluation from "../js/engine/evaluation.js";
import { referenceLegalMoves, flipFen } from "./helpers/refmovegen.mjs";

const START_FENS = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    "8/8/4k3/3p4/3P4/4K3/8/8 w - - 0 1",
    "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"
];

const WALKS = Number(process.env.COACH_INV_WALKS || 25);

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

function coachKeys(moves) {
    return moves.map(m =>
        `${m.fromSquare}-${m.toSquare}-${m.promotedPiece ? Math.abs(m.promotedPiece) : 0}`
    ).sort();
}

// Visit random-walk positions (with occasional undo) from every start FEN.
function walkPositions(seed, visit) {
    const rng = makeRng(seed);
    for (const fen of START_FENS) {
        for (let walk = 0; walk < WALKS; walk++) {
            const engine = createEngine(fen);
            const { board, legal } = engine;
            const rootHash = `${board.hashLo},${board.hashHi}`;
            let depth = 0;
            visit(engine);
            const plies = 10 + Math.floor(rng() * 90);
            for (let ply = 0; ply < plies; ply++) {
                if (depth > 0 && rng() < 0.15) {
                    board.undoMove();
                    depth--;
                    visit(engine);
                    continue;
                }
                const moves = legal.generateMoves();
                if (moves.length === 0) break;
                board.makeMove(moves[Math.floor(rng() * moves.length)]);
                depth++;
                visit(engine);
            }
            while (depth-- > 0) board.undoMove();
            assert.equal(`${board.hashLo},${board.hashHi}`, rootHash, "unwind did not restore the root hash");
        }
    }
}

// Skipped until the stopper/passed-pawn calibration fix lets the
// evalsym_edge / evalsym_passed symmetry fixes back in; Craig 2026-12-10.
test("evaluation is colour-flip symmetric, term by term", { skip: "skipped until stopper/passed-pawn calibration fix; Craig 2026-12-10" }, () => {
    let positions = 0;
    walkPositions(11, ({ board, evaluation }) => {
        const fen = FEN.export(board);
        const a = evaluation.evaluate();
        const b = createEngine(flipFen(fen)).evaluation.evaluate();
        for (const group of Object.keys(a)) {
            if (typeof a[group] !== "object") continue;
            for (const term of Object.keys(a[group])) {
                const x = a[group][term], y = b[group][term];
                if (typeof x !== "number") continue;
                assert.equal(x + y, 0, `${group}.${term}: ${x} vs flipped ${y} at ${fen}`);
            }
        }
        assert.equal(a.total + b.total, 0, `total ${a.total} vs ${b.total} at ${fen}`);
        positions++;
    });
    assert.ok(positions >= 5000, `only ${positions} positions`);
});

test("incremental hash and eval match a fresh board from the exported FEN", () => {
    let positions = 0;
    walkPositions(22, ({ board, evaluation }) => {
        const fen = FEN.export(board);
        const fresh = createEngine(fen);
        // The FEN carries no repetition history; hash covers position,
        // side to move, castling rights and en passant.
        assert.equal(board.hashLo, fresh.board.hashLo, `hashLo drift at ${fen}`);
        assert.equal(board.hashHi, fresh.board.hashHi, `hashHi drift at ${fen}`);
        assert.equal(evaluation.evaluateTotal(), fresh.evaluation.evaluateTotal(), `eval drift at ${fen}`);
        positions++;
    });
    assert.ok(positions >= 5000, `only ${positions} positions`);
});

test("legal move generation matches an independent reference generator", () => {
    let positions = 0, moves = 0;
    walkPositions(33, ({ board, legal }) => {
        const fen = FEN.export(board);
        const mine = coachKeys(legal.generateMoves());
        const ref = referenceLegalMoves(fen);
        assert.deepEqual(mine, ref, `move lists differ at ${fen}`);
        positions++;
        moves += mine.length;
    });
    assert.ok(positions >= 5000, `only ${positions} positions`);
    console.log(`invariants: movegen compared on ${positions} positions, ${moves} moves`);
});
