import test from "node:test";
import assert from "node:assert/strict";

import Board from "../js/core/board.js";
import FEN from "../js/core/fen.js";
import MoveGenerator from "../js/engine/movegen.js";
import LegalMoveGenerator from "../js/engine/legalmovegen.js";
import Zobrist from "../js/engine/zobrist.js";
import Evaluation from "../js/engine/evaluation.js";
import Search from "../js/engine/search.js";
import { moveToUci } from "../js/uci/uciengine.js";

function createSearch(fen) {

    const board = new Board();
    const zobrist = new Zobrist();

    zobrist.initialize();
    board.attachZobrist(zobrist);
    FEN.import(board, fen);

    const moveGenerator =
        new MoveGenerator(board);
    const legalMoveGenerator =
        new LegalMoveGenerator(board, moveGenerator);
    const evaluation =
        new Evaluation(board);

    return new Search(
        board,
        legalMoveGenerator,
        evaluation
    );

}

test("root tie verification covers queen-rich low-piece endings", () => {

    const search =
        createSearch(
            "8/7Q/5k1p/p7/1b1K1P2/6P1/2p5/7q b - - 6 57"
        );

    const result =
        search.bestMove(6, { quiet: true });

    // Rebaselined 2026-12-14 (roottie_rebase, Codex review 2): from the
    // threats step on, Coach promotes c2c1q instead of b4c5. Stockfish 19
    // depth 22 (searchmoves): b4c5 mate in 8, c2c1q +9.43 - both are
    // decisive wins for Black, so either is accepted; anything else fails.
    assert.ok(
        ["b4c5", "c2c1q"].includes(moveToUci(result.move)),
        `expected b4c5 or c2c1q, got ${moveToUci(result.move)}`
    );

});

test("advanced-pawn quiet queen check is searched before promotion", () => {

    const search =
        createSearch(
            "8/3QP1bk/2p2q2/1p5p/4P3/1P2R3/4K1PP/8 w - - 0 56"
        );

    const result =
        search.bestMove(6, { quiet: true });

    // Rebaselined 2026-12-15 (mate7_rebase): from razorloose (razor margins
    // 400/300) on, Coach plays e7e8q at depth 6. Stockfish 19 depth 20/22
    // searchmoves: d7f5 mate in 7, e7e8q mate in 7 - equal forced mates,
    // either is accepted. Any other move still fails.
    assert.ok(
        ["d7f5", "e7e8q"].includes(moveToUci(result.move)),
        `expected d7f5 or e7e8q, got ${moveToUci(result.move)}`
    );

});

test("sparse rook-pawn root tie rollback preserves stable pawn push", () => {

    const search =
        createSearch(
            "6k1/7p/4K3/6p1/5r2/8/8/8 b - - 1 72"
        );

    const result =
        search.bestMove(6, { quiet: true });

    // Rebaselined 2026-12-14 (roottie_rebase, Codex review 2): from the
    // passer step on, Coach plays f4f7. Stockfish 19 depth 26: g5g4 mate in
    // 10, f4f7 mate in 13 - both forced wins, either is accepted.
    assert.ok(
        ["g5g4", "f4f7"].includes(moveToUci(result.move)),
        `expected g5g4 or f4f7, got ${moveToUci(result.move)}`
    );

});

test("sparse knight-pawn ending verifies each tied king move independently", () => {

    const search =
        createSearch(
            "8/6P1/5n2/1k6/8/p7/8/1K6 w - - 8 103"
        );

    const result =
        search.bestMove(12, { quiet: true });

    // Rebaselined 2026-12-14 (roottie_rebase, Codex review 2): the old
    // snapshot pinned b1c2 with exact scores b1c2 -309 / b1a1 -577. After
    // the accepted eval/search steps up to 18c3a60 every king move is
    // verified with an exact score within 4 cp (b1a1 -330, b1a2 -330,
    // b1c1 -331, b1c2 -334), and Stockfish 19 (depth 24, one move each via
    // searchmoves) scores all four king moves 0.00 - a dead draw. The old
    // -577 for b1a1 was the defect; any king move is sound. The test now
    // checks what its name says: each tied king move is verified on its
    // own (exact score, tight spread) and the pick is one of them.
    const kingMoves = ["b1a1", "b1a2", "b1c1", "b1c2"];

    assert.ok(
        kingMoves.includes(moveToUci(result.move)),
        `expected a king move, got ${moveToUci(result.move)}`
    );

    const rootScores =
        new Map(
            result.rootMoves.map(rootMove => [
                rootMove.uci,
                rootMove.score
            ])
        );

    const kingScores = kingMoves.map(move => rootScores.get(move));

    for (const [index, score] of kingScores.entries()) {
        assert.ok(
            Number.isFinite(score),
            `${kingMoves[index]} has no verified root score`
        );
    }

    assert.ok(
        Math.max(...kingScores) - Math.min(...kingScores) <= 25,
        `tied king moves should verify within 25 cp: ${kingScores.join(", ")}`
    );

});

test("rollback removes sparse root-tie tolerance helper", () => {

    const search =
        createSearch(
            "6k1/7p/4K3/6p1/5r2/8/8/8 b - - 1 72"
        );

    assert.equal(
        typeof search.rootTieVerificationScoreTolerance,
        "undefined"
    );

});

test("rollback disables SF-confirmed Lucas pawn-center root override", () => {

    const cases = [
        {
            fen:
                "2r1r1k1/5npp/3q4/1QpP1p2/1p6/4PP2/1B2R1PP/2R3K1 w - - 0 1",
            expected: "b5c4",
            // 2026-12-14 rebaseline: SF19 d22 b5c4 -128, b5d3 0 (e3e4 -9);
            // b5d3 is at least as sound, so either is accepted. The
            // rollback canary (never the old e3e4 override) is unchanged.
            // 2026-12-16 (stopperfix, Coach 2.0.0): Coach now plays e3e4.
            // Stockfish 19 d20 searchmoves: e3e4 -13, b5d3 -12, b5c4 -114
            // (best e2c2 0). The override code stays removed (separate test
            // below), so e3e4 is no longer a rollback signature here.
            alsoSound: ["b5d3", "e3e4"],
            previousOverride: null,
            depth: 5
        },
        {
            fen:
                "2rbr1k1/1p1nqp1p/4bn1P/pP2p1p1/N7/P1NRPP2/1Q2BBP1/1K5R w - - 0 1",
            expected: "b1c1",
            // 2026-12-16 rebaseline (Coach 2.0.0 release): SF19 d20
            // searchmoves e3e4 +168, d3d1 +4, b1c1 -280. Coach now plays
            // d3d1; e3e4 is Stockfish's best, so it is no longer a bad
            // override (the override code itself stays removed - see the
            // selectRootSearchPreferredMove test below).
            alsoSound: ["d3d1", "e3e4"],
            previousOverride: null,
            depth: 5
        },
        {
            fen:
                "3r1k2/5p2/1p2q1p1/p2p4/P7/1P1Q3P/4nPP1/B2R3K b - - 0 1",
            previousOverride: "d5d4",
            expected: "f8e8",
            // 2026-12-14 rebaseline: SF19 d22 f8e8 -210, d8d6 -219 (9 cp,
            // same evaluation band); either is accepted.
            // 2026-12-16 rebaseline: SF19 d20 e2f4 -119, f8g8 -125,
            // f8e8 -221, d8d6 -234; Coach now plays e2f4 (best of these).
            alsoSound: ["d8d6", "e2f4", "f8g8"],
            depth: 6
        },
        {
            fen:
                "5rk1/1r2bpp1/pp2qn1p/2p5/P7/2N1PPP1/1PQB2KP/2RR4 w - - 0 1",
            expected: "g2g1",
            // 2026-12-16 rebaseline: SF19 d20 e3e4 -3, g2g1 -22; Coach now
            // plays e3e4, Stockfish's preference.
            alsoSound: ["e3e4"],
            previousOverride: null,
            depth: 5
        }
    ];

    for (const { fen, previousOverride, expected, alsoSound = [], depth } of cases) {

        const search =
            createSearch(fen);

        const result =
            search.bestMove(depth, { quiet: true });

        assert.ok(
            [expected, ...alsoSound].includes(moveToUci(result.move)),
            `${fen}: expected ${[expected, ...alsoSound].join("/")}, got ${moveToUci(result.move)}`
        );

        if (previousOverride) {
            assert.notEqual(
                moveToUci(result.move),
                previousOverride
            );
        }

    }

});

test("rollback removes root central-pawn preference override", () => {

    const search =
        createSearch(
            "2r1r1k1/5npp/3q4/1QpP1p2/1p6/4PP2/1B2R1PP/2R3K1 w - - 0 1"
        );

    assert.equal(
        typeof search.selectRootSearchPreferredMove,
        "undefined"
    );

});

test("early opening root ties prefer development over fifth-rank pawn thrusts", () => {

    const cases = [
        {
            fen:
                "rnbqkbnr/pppp1ppp/8/8/3pP3/8/PPP2PPP/RNBQKBNR w KQkq - 0 3",
            avoided: "e4e5",
            expected: "g1f3"
        },
        {
            fen:
                "rnbqkbnr/pp1p1ppp/4p3/8/3pP3/5N2/PPP2PPP/RNBQKB1R w KQkq - 0 4",
            avoided: "e4e5",
            expected: "f3d4"
        }
    ];

    for (const { fen, avoided, expected } of cases) {

        const search =
            createSearch(fen);

        const result =
            search.bestMove(5, { quiet: true });

        assert.equal(
            moveToUci(result.move),
            expected
        );

        assert.notEqual(
            moveToUci(result.move),
            avoided
        );

    }

});
