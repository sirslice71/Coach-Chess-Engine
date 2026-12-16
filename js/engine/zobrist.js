//======================================
// zobrist.js
//======================================

import { Piece } from "../core/piece.js";
import { Squares } from "../core/square.js";
import Move, { MoveFlags } from "../core/move.js";

export default class Zobrist {

    constructor() {

        //----------------------------------
        // Piece Keys
        //----------------------------------
        // [piece][square]
        //----------------------------------

        this.pieces = [];

        //----------------------------------
        // Side To Move
        //----------------------------------

        this.side = 0n;

        //----------------------------------
        // Castling Rights
        //----------------------------------

        this.castling = [];

        //----------------------------------
        // En Passant Files
        //----------------------------------

        this.enPassant = [];

        //----------------------------------
        // Random Generator
        //----------------------------------
        // Deterministic PRNG Seed
        //----------------------------------
        // Fixed seed so Zobrist keys are
        // identical every run.
        //----------------------------------

        this.seed = 0xC9345525;

    }

    //----------------------------------
    // Initialize
    //----------------------------------

    initialize() {

        //----------------------------------
        // Piece Keys
        //----------------------------------

        this.pieces =

            Array.from(

                { length: 12 },

                () => Array(64)

            );

        for (let piece = 0; piece < 12; piece++) {

            for (let square = 0; square < 64; square++) {

                this.pieces[piece][square] = this.random64();

            }

        }

        //----------------------------------
        // Side
        //----------------------------------

        this.side = this.random64();

        //----------------------------------
        // Castling
        //----------------------------------

        this.castling = Array(16);

        for (let i = 0; i < 16; i++) {

            this.castling[i] = this.random64();

        }

        //----------------------------------
        // En Passant
        //----------------------------------

        this.enPassant = Array(8);

        for (let i = 0; i < 8; i++) {

            this.enPassant[i] = this.random64();

        }


        this.buildHalves();
    }

    //----------------------------------
    // 32-bit halves of every key (exact split of the BigInt keys
    // above). Hot paths keep the position hash as two int32
    // numbers (board.hashLo / board.hashHi) and XOR these, which
    // avoids BigInt allocation entirely. The BigInt keys stay the
    // source of truth so hashes are bit-for-bit unchanged.
    //----------------------------------

    buildHalves() {

        const lo = k => Number(k & 0xffffffffn) | 0;
        const hi = k => Number((k >> 32n) & 0xffffffffn) | 0;

        // index = pieceIndex(piece) * 64 + square
        this.pieceLo = new Int32Array(12 * 64);
        this.pieceHi = new Int32Array(12 * 64);
        for (let p = 0; p < 12; p++) {
            for (let sq = 0; sq < 64; sq++) {
                this.pieceLo[p * 64 + sq] = lo(this.pieces[p][sq]);
                this.pieceHi[p * 64 + sq] = hi(this.pieces[p][sq]);
            }
        }
        this.sideLo = lo(this.side);
        this.sideHi = hi(this.side);
        this.castlingLo = new Int32Array(16);
        this.castlingHi = new Int32Array(16);
        for (let c = 0; c < 16; c++) {
            this.castlingLo[c] = lo(this.castling[c]);
            this.castlingHi[c] = hi(this.castling[c]);
        }
        this.epLo = new Int32Array(8);
        this.epHi = new Int32Array(8);
        for (let f = 0; f < 8; f++) {
            this.epLo[f] = lo(this.enPassant[f]);
            this.epHi[f] = hi(this.enPassant[f]);
        }

    }

    // Piece value (+-1..6) -> pieceIndex * 64 offset.
    static pieceOffset(piece) {
        return piece > 0 ? (piece - 1) * 64 : (5 - piece) * 64;
    }

    // Set board.hashLo / board.hashHi from scratch.
    generateInto(board) {
        const key = this.generate(board);
        board.hashLo = Number(key & 0xffffffffn) | 0;
        board.hashHi = Number((key >> 32n) & 0xffffffffn) | 0;
    }

    // Incremental update of board.hashLo/hashHi for a move that has
    // just been applied (same XOR sequence as updateHash()).
    applyMoveHalves(board, move, history) {

        const PL = this.pieceLo, PH = this.pieceHi;
        let lo = board.hashLo, hi = board.hashHi;
        let o = Zobrist.pieceOffset(move.piece);

        lo ^= PL[o + move.fromSquare]; hi ^= PH[o + move.fromSquare];
        lo ^= PL[o + move.toSquare]; hi ^= PH[o + move.toSquare];

        const flags = move.flags;

        if (
            move.capturedPiece !== Piece.EMPTY &&
            !(flags & MoveFlags.EN_PASSANT)
        ) {
            const c = Zobrist.pieceOffset(move.capturedPiece) + move.toSquare;
            lo ^= PL[c]; hi ^= PH[c];
        }

        const cb = this.castlingIndex(history);
        const ca = this.castlingIndex(board);
        lo ^= this.castlingLo[cb]; hi ^= this.castlingHi[cb];
        lo ^= this.castlingLo[ca]; hi ^= this.castlingHi[ca];

        if (history.enPassantSquare !== -1) {
            const f = history.enPassantSquare & 7;
            lo ^= this.epLo[f]; hi ^= this.epHi[f];
        }
        if (board.enPassantSquare !== -1) {
            const f = board.enPassantSquare & 7;
            lo ^= this.epLo[f]; hi ^= this.epHi[f];
        }
        lo ^= this.sideLo; hi ^= this.sideHi;

        if (flags & (MoveFlags.CASTLE_KING | MoveFlags.CASTLE_QUEEN)) {
            let a, b, r;
            if (flags & MoveFlags.CASTLE_KING) {
                if (move.piece === Piece.WK) { r = Piece.WR; a = Squares.H1; b = Squares.F1; }
                else { r = Piece.BR; a = Squares.H8; b = Squares.F8; }
            }
            else {
                if (move.piece === Piece.WK) { r = Piece.WR; a = Squares.A1; b = Squares.D1; }
                else { r = Piece.BR; a = Squares.A8; b = Squares.D8; }
            }
            const ro = Zobrist.pieceOffset(r);
            lo ^= PL[ro + a]; hi ^= PH[ro + a];
            lo ^= PL[ro + b]; hi ^= PH[ro + b];
        }

        if (flags & MoveFlags.PROMOTION) {
            lo ^= PL[o + move.toSquare]; hi ^= PH[o + move.toSquare];
            const po = Zobrist.pieceOffset(move.promotedPiece) + move.toSquare;
            lo ^= PL[po]; hi ^= PH[po];
        }

        if (flags & MoveFlags.EN_PASSANT) {
            const e = move.piece === Piece.WP
                ? Zobrist.pieceOffset(Piece.BP) + move.toSquare + 8
                : Zobrist.pieceOffset(Piece.WP) + move.toSquare - 8;
            lo ^= PL[e]; hi ^= PH[e];
        }

        board.hashLo = lo;
        board.hashHi = hi;

    }

    random64() {

        const hi = BigInt(this.nextRandom());

        const lo = BigInt(this.nextRandom());

        return (hi << 32n) | lo;

    }

    nextRandom() {

        let x = this.seed >>> 0;

        x ^= x << 13;
        x ^= x >>> 17;
        x ^= x << 5;

        this.seed = x >>> 0;

        return this.seed;

    }

    //----------------------------------
    // Piece Index
    //----------------------------------

    pieceIndex(piece) {

        switch (piece) {

            case Piece.WP: return 0;
            case Piece.WN: return 1;
            case Piece.WB: return 2;
            case Piece.WR: return 3;
            case Piece.WQ: return 4;
            case Piece.WK: return 5;

            case Piece.BP: return 6;
            case Piece.BN: return 7;
            case Piece.BB: return 8;
            case Piece.BR: return 9;
            case Piece.BQ: return 10;
            case Piece.BK: return 11;

        }

        return -1;

    }

    //----------------------------------
    // Piece -> Zobrist Index
    //----------------------------------

    pieceIndex(piece) {

        switch (piece) {

            case Piece.WP: return 0;
            case Piece.WN: return 1;
            case Piece.WB: return 2;
            case Piece.WR: return 3;
            case Piece.WQ: return 4;
            case Piece.WK: return 5;

            case Piece.BP: return 6;
            case Piece.BN: return 7;
            case Piece.BB: return 8;
            case Piece.BR: return 9;
            case Piece.BQ: return 10;
            case Piece.BK: return 11;

            default:
                return -1;

        }

    }

    //----------------------------------
    // Generate Hash
    //----------------------------------

    generate(board) {

        let hash = 0n;

        //----------------------------------
        // Pieces
        //----------------------------------

        for (let square = 0; square < 64; square++) {

            const piece = board.squares[square];

            if (piece === Piece.EMPTY)
                continue;

            const index = this.pieceIndex(piece);

            hash ^= this.pieces[index][square];

        }

        //----------------------------------
        // Side to Move
        //----------------------------------

        if (board.sideToMove < 0) {

            hash ^= this.side;

        }

        //----------------------------------
        // Castling
        //----------------------------------

        hash ^= this.castling[
            this.castlingIndex(board)
        ];

        //----------------------------------
        // En Passant
        //----------------------------------

        if (board.enPassantSquare !== -1) {

            const file = board.enPassantSquare & 7;

            hash ^= this.enPassant[file];

        }

        return hash;

    }

    verify(board) {

        return board.hashKey === this.generate(board);

    }

    //----------------------------------
    // Castling Index
    //----------------------------------

    castlingIndex(position) {

        if (Number.isInteger(position.castlingRightsBefore)) {

            return position.castlingRightsBefore;

        }

        const rights =
            position.castlingRights;

        let index = 0;

        if (rights.whiteKingSide)
            index |= 1;

        if (rights.whiteQueenSide)
            index |= 2;

        if (rights.blackKingSide)
            index |= 4;

        if (rights.blackQueenSide)
            index |= 8;

        return index;

    }

    //----------------------------------
    // Verify Hash
    //----------------------------------

    verify(board) {

        return board.hashKey === this.generate(board);

    }

    //----------------------------------
    // Toggle Piece
    //----------------------------------

    togglePiece(

        hash,

        piece,

        square

    ) {

        const index = this.pieceIndex(piece);

        return hash ^ this.pieces[index][square];

    }

    //----------------------------------
    // Toggle Side
    //----------------------------------

    toggleSide(hash) {

        return hash ^ this.side;

    }

    //----------------------------------
    // Toggle Castling
    //----------------------------------

    toggleCastling(

        hash,

        board

    ) {

        return hash ^

            this.castling[

                this.castlingIndex(board)

            ];

    }

    //----------------------------------
    // Toggle En Passant
    //----------------------------------

    toggleEnPassant(

        hash,

        file

    ) {

        return hash ^ this.enPassant[file];

    }

    //----------------------------------
    // Update Hash
    //----------------------------------

    updateHash(

        hash,

        move,

        history,

        board

    ) {

        hash = this.updatePieces(

            hash,

            move

        );

        hash = this.updatePositionState(

            hash,

            history,

            board

        );

        hash = this.updateSpecialMoves(

            hash,

            move

        );

        return hash;

    }

    //----------------------------------
    // Update Pieces
    //----------------------------------

    updatePieces(

        hash,

        move

    ) {

        //----------------------------------
        // Moving Piece
        //----------------------------------

        hash = this.togglePiece(

            hash,

            move.piece,

            move.fromSquare

        );

        hash = this.togglePiece(

            hash,

            move.piece,

            move.toSquare

        );

        //----------------------------------
        // Capture
        //----------------------------------

        if (

            move.capturedPiece !== Piece.EMPTY &&

            !(move.flags & MoveFlags.EN_PASSANT)

        ) {

            hash = this.togglePiece(

                hash,

                move.capturedPiece,

                move.toSquare

            );

        }

        return hash;

    }

    //----------------------------------
    // Position State
    //----------------------------------

    updatePositionState(

        hash,

        history,

        board

    ) {

        //----------------------------------
        // Castling
        //----------------------------------

        hash ^= this.castling[
            this.castlingIndex(history)
        ];

        hash ^= this.castling[
            this.castlingIndex(board)
        ];

        //----------------------------------
        // En Passant
        //----------------------------------

        if (history.enPassantSquare !== -1) {

            hash ^= this.enPassant[
                history.enPassantSquare & 7
            ];

        }

        if (board.enPassantSquare !== -1) {

            hash ^= this.enPassant[
                board.enPassantSquare & 7
            ];

        }

        //----------------------------------
        // Side
        //----------------------------------

        hash ^= this.side;

        return hash;

    }

    //----------------------------------
    // Special Moves
    //----------------------------------

    updateSpecialMoves(

        hash,

        move

    ) {

        //----------------------------------
        // Castling
        //----------------------------------

        if (move.flags & MoveFlags.CASTLE_KING) {

            if (move.piece === Piece.WK) {

                hash = this.togglePiece(
                    hash,
                    Piece.WR,
                    Squares.H1
                );

                hash = this.togglePiece(
                    hash,
                    Piece.WR,
                    Squares.F1
                );

            }

            else {

                hash = this.togglePiece(
                    hash,
                    Piece.BR,
                    Squares.H8
                );

                hash = this.togglePiece(
                    hash,
                    Piece.BR,
                    Squares.F8
                );

            }

        }

        if (move.flags & MoveFlags.CASTLE_QUEEN) {

            if (move.piece === Piece.WK) {

                hash = this.togglePiece(
                    hash,
                    Piece.WR,
                    Squares.A1
                );

                hash = this.togglePiece(
                    hash,
                    Piece.WR,
                    Squares.D1
                );

            }

            else {

                hash = this.togglePiece(
                    hash,
                    Piece.BR,
                    Squares.A8
                );

                hash = this.togglePiece(
                    hash,
                    Piece.BR,
                    Squares.D8
                );

            }

        }

        //----------------------------------
        // Promotion
        //----------------------------------

        if (move.flags & MoveFlags.PROMOTION) {

            //----------------------------------
            // Remove promoted pawn
            //----------------------------------

            hash = this.togglePiece(

                hash,

                move.piece,

                move.toSquare

            );

            //----------------------------------
            // Add promoted piece
            //----------------------------------

            hash = this.togglePiece(

                hash,

                move.promotedPiece,

                move.toSquare

            );

        }

        //----------------------------------
        // En Passant Capture
        //----------------------------------

        if (move.flags & MoveFlags.EN_PASSANT) {

            if (move.piece === Piece.WP) {

                hash = this.togglePiece(

                    hash,

                    Piece.BP,

                    move.toSquare + 8

                );

            }

            else {

                hash = this.togglePiece(

                    hash,

                    Piece.WP,

                    move.toSquare - 8

                );

            }

        }

        return hash;

    }


}
