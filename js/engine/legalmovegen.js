//==================================================
// legalmovegen.js
//==================================================

import Attack from "./attack.js";
import FEN from "../core/fen.js";
import EngineDebug from "../dev/enginedebug.js";
import { MoveFlags } from "../core/move.js";
import { Piece } from "../core/piece.js";

//======================================================
// Conservative legality fast path ("Candidate B" -- see
// ARCHITECTURE-LEGALITY-REPORT.md for the full proof and audit).
//
// The authoritative legality test below (makeMove -> is-own-king-
// attacked -> undoMove) is unconditionally correct but pays a full
// board make/undo plus a ray-scan for every pseudo-legal move, even
// though most moves cannot possibly expose the mover's own king.
//
// PROOF (informal, see the architecture report for the full writeup):
// A move can only expose the mover's own king to check by one of:
//   (a) uncovering a rook/bishop/queen line to the king that the
//       moved piece was blocking -- requires the moved piece's ORIGIN
//       square to be collinear (same rank, file, or diagonal) with
//       the king, since a blocker must sit ON the line it blocks;
//   (b) the move being a response to an EXISTING check (only possible
//       if the side is already in check);
//   (c) a king move to a newly-unsafe square, including the square
//       the king itself just vacated;
//   (d) castling through/out of/into check;
//   (e) an en-passant double-pawn-removal opening a rank line to the
//       king that an ordinary capture never would.
// If the side is not currently in check, the move is not a king
// move, not castling, not en passant, and the moving piece's ORIGIN
// square is not collinear with the mover's own king, then none of
// (a)-(e) can apply, and the move cannot expose the mover's own king.
// It is therefore legal without make/undo.
//
// Every other move (in check, king move, castling, en passant, or
// origin square aligned with the own king) still uses the
// unconditional make/undo fallback below -- this fast path can only
// ever ACCEPT moves the fallback would also accept; it never rejects
// a move the fallback would accept, and it is never consulted for
// anything the proof does not cover.
//======================================================

function alignedWithKing(square, kingSquare) {
    const f1 = square & 7, r1 = square >> 3;
    const f2 = kingSquare & 7, r2 = kingSquare >> 3;
    if (f1 === f2 || r1 === r2) return true;
    return Math.abs(f1 - f2) === Math.abs(r1 - r2);
}

// Returns true only when legality is PROVEN by the argument above --
// see the proof conditions (i)-(v) in the architecture report. Pure,
// no board mutation, no allocation.
function provenLegalWithoutMakeUndo(move, ownKing) {
    if (move.piece === Piece.WK || move.piece === Piece.BK) return false;
    if (move.flags & (MoveFlags.CASTLE_KING | MoveFlags.CASTLE_QUEEN)) return false;
    if (move.flags & MoveFlags.EN_PASSANT) return false;
    return !alignedWithKing(move.fromSquare, ownKing);
}

export default class LegalMoveGenerator {

    // Master switch for the fast path proven above. True is this
    // candidate branch's shipped behavior; set to false to reproduce
    // the unconditional make/undo baseline within the same process
    // (used by the differential-testing harness for direct A/B
    // comparison without needing a second worktree).
    static FAST_PATH_ENABLED = true;

    // Lightweight, always-cheap counters (two integer increments),
    // disabled by default -- mirrors the pattern used elsewhere in
    // this codebase for optional route/diagnostic counters. Reset with
    // resetDiagnostics(). No effect on behavior either way.
    static diagnosticsEnabled = false;
    static diagnostics = { fastPathAccepts: 0, fallbackChecks: 0 };
    static resetDiagnostics() {
        LegalMoveGenerator.diagnostics.fastPathAccepts = 0;
        LegalMoveGenerator.diagnostics.fallbackChecks = 0;
    }

    constructor(board, moveGenerator) {

        this.board = board;
        this.moveGenerator = moveGenerator;

    }

    generateMoves(capturesOnly = false) {

        const legalMoves = [];

        //----------------------------------
        // Generate Pseudo Legal Moves
        //----------------------------------

        const pseudoMoves =

            this.moveGenerator.generateMoves(
                capturesOnly
            );

        //----------------------------------
        // Conservative fast path: computed once per call, not once
        // per move. If the side is in check, every move for this
        // call falls back to the authoritative check below --
        // response-to-check legality is out of this fast path's
        // proven scope entirely.
        //----------------------------------

        const sideInCheck = this.board.isInCheck();
        const ownKing =
            this.board.sideToMove > 0
                ? this.board.whiteKing
                : this.board.blackKing;

        //----------------------------------
        // Test Legality
        //----------------------------------

        for (const move of pseudoMoves) {

            if (LegalMoveGenerator.FAST_PATH_ENABLED && !sideInCheck && provenLegalWithoutMakeUndo(move, ownKing)) {

                legalMoves.push(move);

                if (LegalMoveGenerator.diagnosticsEnabled) {
                    LegalMoveGenerator.diagnostics.fastPathAccepts++;
                }

                continue;

            }

            if (LegalMoveGenerator.diagnosticsEnabled) {
                LegalMoveGenerator.diagnostics.fallbackChecks++;
            }

            this.board.makeMove(move);

            // sideToMove has already switched.
            // Test the king that just moved.

            const kingSquare =

                this.board.sideToMove > 0

                    ? this.board.blackKing

                    : this.board.whiteKing;

            const illegal =

                Attack.isSquareAttacked(

                    this.board,

                    kingSquare,

                    this.board.sideToMove > 0

                );

            this.board.undoMove();

            if (!illegal) {

                legalMoves.push(move);

            }

        }

        return legalMoves;

    }

    //----------------------------------
    // Has Any Legal Move (early exit)
    //
    // Stalemate test for quiescence. Generates pseudo-legal moves one
    // piece at a time (non-king pieces first: most are proven legal
    // without make/undo) and returns on the first legal one. Castling
    // is never needed: if castling is legal, the king step toward the
    // rook is legal too.
    //----------------------------------

    isLegalMove(move, sideInCheck, ownKing) {

        if (LegalMoveGenerator.FAST_PATH_ENABLED && !sideInCheck && provenLegalWithoutMakeUndo(move, ownKing)) {
            return true;
        }

        this.board.makeMove(move);

        const kingSquare =
            this.board.sideToMove > 0
                ? this.board.blackKing
                : this.board.whiteKing;

        const illegal =
            Attack.isSquareAttacked(
                this.board,
                kingSquare,
                this.board.sideToMove > 0
            );

        this.board.undoMove();

        return !illegal;

    }

    hasLegalMove() {

        const board = this.board;
        const gen = this.moveGenerator;
        const side = board.sideToMove > 0 ? board.whitePieces : board.blackPieces;
        const sideInCheck = board.isInCheck();
        const ownKing = board.sideToMove > 0 ? board.whiteKing : board.blackKing;
        const moves = [];

        const groups = [
            [side.knights, "generateKnightMoves"],
            [side.bishops, "generateBishopMoves"],
            [side.rooks, "generateRookMoves"],
            [side.queens, "generateQueenMoves"],
            [side.pawns, "generatePawnMoves"],
            [side.king, "generateKingMoves"]
        ];

        for (const [squares, fn] of groups) {
            for (const square of squares) {
                moves.length = 0;
                gen[fn](square, board.pieceAt(square), moves, false);
                for (let i = 0; i < moves.length; i++) {
                    if (this.isLegalMove(moves[i], sideInCheck, ownKing)) {
                        return true;
                    }
                }
            }
        }

        return false;

    }

    //----------------------------------
    // Has Any Legal King/Pawn Move (fast path)
    //
    //----------------------------------
    // Cheap "does a legal move exist" proofs (no allocation, no
    // move list). Each helper returns true ONLY on proof -- a
    // legal move it can certify from board state alone. False
    // means "unknown", never "no legal move": the caller must
    // fall back to the full test. All three assume the side to
    // move is NOT in check (the qsearch stalemate guard, the only
    // caller, guarantees it): out of check, a pseudo-legal move
    // whose origin is not aligned with the own king cannot expose
    // it (see provenLegalWithoutMakeUndo), so it is legal without
    // make/undo. En passant and castling are never certified here
    // -- they need the full test.
    //
    //   pawnHasProvenMove: a non-aligned pawn with a forward push
    //     or a capture (not en passant) to an empty/enemy square.
    //   kingHasFlightSquare: a king neighbour, empty or enemy
    //     (never the enemy king), not attacked by the enemy.
    //   pieceHasProvenMove: a knight/bishop/rook/queen with a
    //     pseudo-legal move from a non-aligned origin -- knight
    //     targets from the attack table, sliders by walking the
    //     precomputed rays to the first occupied square.
    //----------------------------------

    pawnHasProvenMove() {

        const board = this.board;
        const white = board.sideToMove > 0;
        const side = white ? board.whitePieces : board.blackPieces;
        const ownKing = white ? board.whiteKing : board.blackKing;
        const dir = white ? -8 : 8;

        for (const square of side.pawns) {

            if (alignedWithKing(square, ownKing)) continue;

            const oneForward = square + dir;

            if (
                oneForward >= 0 && oneForward < 64 &&
                board.pieceAt(oneForward) === Piece.EMPTY
            ) {
                return true;
            }

            const fromFile = square & 7;

            for (const off of white ? [-9, -7] : [7, 9]) {

                const target = square + off;

                if (target < 0 || target > 63) continue;
                if (Math.abs((target & 7) - fromFile) !== 1) continue;

                const tp = board.pieceAt(target);

                if (
                    tp !== Piece.EMPTY &&
                    (tp > 0) !== white &&
                    Math.abs(tp) !== 6
                ) {
                    return true;
                }

            }

        }

        return false;

    }

    kingHasFlightSquare() {

        const board = this.board;
        const white = board.sideToMove > 0;
        const ownKing = white ? board.whiteKing : board.blackKing;
        const byWhite = !white;
        const kf = ownKing & 7, kr = ownKing >> 3;

        for (let df = -1; df <= 1; df++) {
            for (let dr = -1; dr <= 1; dr++) {
                if (df === 0 && dr === 0) continue;
                const f = kf + df, r = kr + dr;
                if (f < 0 || f > 7 || r < 0 || r > 7) continue;
                const sq = (r << 3) | f;
                const target = board.pieceAt(sq);
                if (target !== Piece.EMPTY && (target > 0) === white) continue;
                if (target !== Piece.EMPTY && Math.abs(target) === 6) continue;
                if (!Attack.isSquareAttacked(board, sq, byWhite)) {
                    return true;
                }
            }
        }

        return false;

    }

    pieceHasProvenMove() {

        const board = this.board;
        const white = board.sideToMove > 0;
        const side = white ? board.whitePieces : board.blackPieces;
        const ownKing = white ? board.whiteKing : board.blackKing;

        // Knights: targets from the attack table. A target that is
        // empty or an enemy piece (never the enemy king) is a
        // pseudo-legal move; from a non-aligned origin it is legal.
        for (const square of side.knights) {

            if (alignedWithKing(square, ownKing)) continue;

            const targets = Attack.KNIGHT_FROM[square];

            for (let i = 0; i < targets.length; i++) {

                const tp = board.pieceAt(targets[i]);

                if (
                    tp === Piece.EMPTY ||
                    ((tp > 0) !== white && Math.abs(tp) !== 6)
                ) {
                    return true;
                }

            }

        }

        // Sliders: walk each precomputed ray to the first occupied
        // square. An empty square on the way, or an enemy piece
        // (never the enemy king) at the end of the ray, is a
        // pseudo-legal move; from a non-aligned origin it is legal.
        // An aligned slider may still have a legal move along its
        // pin line, but that needs make/undo -- the full test's job.
        const sliderGroups = [
            [side.bishops, 0, 4],
            [side.rooks, 4, 8],
            [side.queens, 0, 8]
        ];

        for (const [squares, d0, d1] of sliderGroups) {

            for (const square of squares) {

                if (alignedWithKing(square, ownKing)) continue;

                for (let d = d0; d < d1; d++) {

                    const ray = Attack.RAY[square * 8 + d];

                    for (let i = 0; i < ray.length; i++) {

                        const tp = board.pieceAt(ray[i]);

                        if (tp === Piece.EMPTY) {
                            return true;
                        }

                        if ((tp > 0) !== white && Math.abs(tp) !== 6) {
                            return true;
                        }

                        break;

                    }

                }

            }

        }

        return false;

    }

    // True only when a legal move is PROVEN by the cheap tests
    // above (pawn push/capture, king flight, or a non-aligned
    // piece's pseudo-legal move). False means "unknown" -- call
    // hasLegalMove() to decide. Never returns a false positive:
    // every certified move satisfies provenLegalWithoutMakeUndo.
    // Caller must guarantee the side to move is not in check.
    hasLegalMoveQuick() {

        return (
            this.pawnHasProvenMove() ||
            this.kingHasFlightSquare() ||
            this.pieceHasProvenMove()
        );

    }

    // Same question as hasLegalMove() but only for a side with king +
    // pawns, and without generating any pseudo-legal move list. Caller
    // guarantees the side to move has no other pieces and passes the
    // in-check status it already computed (we are never called in
    // check, so this is just a cheap assert-free parameter).
    //
    // Cost tiers, cheapest first -- the question is settled by the
    // cheapest tier that can prove a move:
    //   1. Pawns, pieceAt only (pawnHasProvenMove above). In
    //      king+pawns endgames a pawn can usually push, so this
    //      settles most calls with a few pieceAt lookups and no
    //      attack test at all. Only valid out of check: in check a
    //      pawn push does not by itself answer the check, so
    //      in-check positions skip straight to tiers 2-3.
    //   2. King flight (kingHasFlightSquare above).
    //   3. Fallback: an aligned pawn -- or an en-passant candidate,
    //      which removes two pawns and can open a rank line -- is
    //      tested with the authoritative isLegalMove() on its
    //      generated moves. No allocation, no make/undo on tiers 1-2.
    //----------------------------------

    hasLegalKingOrPawnMove(sideInCheck) {

        const board = this.board;
        const white = board.sideToMove > 0;
        const side = white ? board.whitePieces : board.blackPieces;
        const ownKing = white ? board.whiteKing : board.blackKing;
        const dir = white ? -8 : 8;

        if (!sideInCheck && this.pawnHasProvenMove()) {
            return true;
        }

        if (this.kingHasFlightSquare()) {
            return true;
        }

        // Tier 3: aligned pawns and en-passant candidates. Only
        // reached when tiers 1-2 proved nothing -- a pawn with no
        // move at all costs nothing here, and a non-aligned pawn
        // with a push/capture already returned above (out of check).
        // In check, every pawn with a move candidate goes through
        // the full test instead: a push may be the move that blocks
        // the check, and tier 1's proof does not apply there.
        for (const square of side.pawns) {

            const aligned = alignedWithKing(square, ownKing);
            const oneForward = square + dir;
            const canPush =
                oneForward >= 0 && oneForward < 64 &&
                board.pieceAt(oneForward) === Piece.EMPTY;

            const fromFile = square & 7;
            let canCapture = false;
            let hasEp = false;

            for (const off of white ? [-9, -7] : [7, 9]) {
                const target = square + off;
                if (target < 0 || target > 63) continue;
                if (Math.abs((target & 7) - fromFile) !== 1) continue;
                const tp = board.pieceAt(target);
                if (target === board.enPassantSquare && tp === Piece.EMPTY) {
                    hasEp = true;
                } else if (tp !== Piece.EMPTY && (tp > 0) !== white && Math.abs(tp) !== 6) {
                    canCapture = true;
                }
            }

            if ((canPush || canCapture || hasEp) && (aligned || sideInCheck)) {
                const moves = [];
                this.moveGenerator.generatePawnMoves(square, board.pieceAt(square), moves, false);
                for (let i = 0; i < moves.length; i++) {
                    if (this.isLegalMove(moves[i], sideInCheck, ownKing)) {
                        return true;
                    }
                }
            } else if (hasEp && !aligned) {
                const moves = [];
                this.moveGenerator.generatePawnMoves(square, board.pieceAt(square), moves, false);
                for (let i = 0; i < moves.length; i++) {
                    if ((moves[i].flags & MoveFlags.EN_PASSANT) &&
                        this.isLegalMove(moves[i], sideInCheck, ownKing)) {
                        return true;
                    }
                }
            }

        }

        return false;

    }

    //----------------------------------
    // Generate Legal Captures
    //----------------------------------

    generateCaptures() {

        return this.generateMoves(true);

    }

}
