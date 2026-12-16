//======================================
// see.js
//======================================

import { Piece, PieceValue } from "../core/piece.js";
import Attack from "./attack.js";

const KNIGHT_OFFSETS = [
    -17, -15, -10, -6,
    6, 10, 15, 17
];

const KING_OFFSETS = [
    -9, -8, -7,
    -1, 1,
    7, 8, 9
];

const BISHOP_DIRECTIONS = [
    -9, -7, 7, 9
];

const ROOK_DIRECTIONS = [
    -8, -1, 1, 8
];

const SEE_SCRATCH = new Array(64).fill(0);

// Pawn attacker squares in the SAME order as findPawnAttackers()
// (white: +7 then +9; black: -7 then -9).
const PAWN_FROM = { white: new Array(64), black: new Array(64) };
for (let sq = 0; sq < 64; sq++) {
    const w = [], b = [];
    for (const o of [7, 9]) {
        const t = sq + o;
        if (t >= 0 && t <= 63 && Math.abs((t & 7) - (sq & 7)) === 1) w.push(t);
    }
    for (const o of [-7, -9]) {
        const t = sq + o;
        if (t >= 0 && t <= 63 && Math.abs((t & 7) - (sq & 7)) === 1) b.push(t);
    }
    PAWN_FROM.white[sq] = Int8Array.from(w);
    PAWN_FROM.black[sq] = Int8Array.from(b);
}

export default class SEE {

    static evaluateCapture(board, move) {

        if (!move.isCapture()) {

            return 0;

        }

        return this.exchange(board, move);

    }

    //----------------------------------
    // Idea 15: SEE of any move, quiet moves included. A quiet move
    // starts the exchange with a gain of 0 (nothing captured), so the
    // result is <= 0 and says how much material the moved piece loses
    // to the opponent's best capture sequence on its destination.
    //----------------------------------

    static evaluateMove(board, move) {

        return this.exchange(board, move);

    }

    static exchange(board, move) {

        const occupied = SEE_SCRATCH;
        const squares = board.squares;
        for (let i = 0; i < 64; i++) occupied[i] = squares[i];

        const capturedPiece =
            move.isEnPassant()

                ? move.piece > 0
                    ? Piece.BP
                    : Piece.WP

                : move.isCapture()
                    ? move.capturedPiece
                    : Piece.EMPTY;

        const promotionGain =
            move.isPromotion()

                ? this.pieceValue(move.promotedPiece) -
                    this.pieceValue(move.piece)

                : 0;

        const gains = [
            this.pieceValue(capturedPiece) +
            promotionGain
        ];

        const captureSquare =
            move.toSquare;

        let pieceOnSquare =
            move.isPromotion()
                ? move.promotedPiece
                : move.piece;

        occupied[move.fromSquare] = Piece.EMPTY;

        if (move.isEnPassant()) {

            const pawnSquare =
                move.piece > 0
                    ? move.toSquare + 8
                    : move.toSquare - 8;

            occupied[pawnSquare] = Piece.EMPTY;

        }

        occupied[captureSquare] =
            pieceOnSquare;

        let whiteKingSquare =
            board.whiteKing;

        let blackKingSquare =
            board.blackKing;

        let side =
            move.piece > 0
                ? -1
                : 1;

        let depth = 0;

        while (true) {

            const attacker =
                this.findLeastValuableAttacker(
                    occupied,
                    captureSquare,
                    side,
                    whiteKingSquare,
                    blackKingSquare
                );

            if (!attacker) {

                break;

            }

            depth++;

            gains[depth] =
                this.pieceValue(pieceOnSquare) -
                gains[depth - 1];

            occupied[attacker.square] =
                Piece.EMPTY;

            pieceOnSquare =
                attacker.piece;

            if (attacker.piece === Piece.WK) {

                whiteKingSquare = captureSquare;

            }

            else if (attacker.piece === Piece.BK) {

                blackKingSquare = captureSquare;

            }

            occupied[captureSquare] =
                pieceOnSquare;

            side *= -1;

        }

        while (depth > 0) {

            gains[depth - 1] =
                -Math.max(
                    -gains[depth - 1],
                    gains[depth]
                );

            depth--;

        }

        return gains[0] || 0;

    }

    //----------------------------------
    // Lazy least-valuable-attacker search. Visits candidates in
    // exactly the order the old eager version built its list
    // (pawns, knights, bishops, rooks, queens, king; each in its
    // original offset/direction order) and returns the first one
    // that passes the same legality test, without building the
    // intermediate arrays. Ray order: Attack.RAY d0-3 = -9,-7,7,9
    // (BISHOP_DIRECTIONS), d4-7 = -8,-1,1,8 (ROOK_DIRECTIONS).
    //----------------------------------

    static findLeastValuableAttacker(
        occupied,
        square,
        side,
        whiteKingSquare,
        blackKingSquare
    ) {

        let list, i, t;

        const pawn = side > 0 ? Piece.WP : Piece.BP;
        list = side > 0 ? PAWN_FROM.white[square] : PAWN_FROM.black[square];
        for (i = 0; i < list.length; i++) {
            t = list[i];
            if (occupied[t] === pawn &&
                this.legalAttackerAt(occupied, square, t, pawn, side, whiteKingSquare, blackKingSquare))
                return { square: t, piece: pawn };
        }

        const knight = side > 0 ? Piece.WN : Piece.BN;
        list = Attack.KNIGHT_FROM[square];
        for (i = 0; i < list.length; i++) {
            t = list[i];
            if (occupied[t] === knight &&
                this.legalAttackerAt(occupied, square, t, knight, side, whiteKingSquare, blackKingSquare))
                return { square: t, piece: knight };
        }

        const RAY = Attack.RAY;
        const base = square * 8;
        const bishop = side > 0 ? Piece.WB : Piece.BB;
        const rook = side > 0 ? Piece.WR : Piece.BR;
        const queen = side > 0 ? Piece.WQ : Piece.BQ;

        // bishops (d 0-3), rooks (d 4-7), queens (d 0-7)
        for (let pass = 0; pass < 3; pass++) {
            const piece = pass === 0 ? bishop : pass === 1 ? rook : queen;
            const d0 = pass === 1 ? 4 : 0;
            const d1 = pass === 0 ? 4 : 8;
            for (let d = d0; d < d1; d++) {
                const ray = RAY[base + d];
                for (i = 0; i < ray.length; i++) {
                    t = ray[i];
                    const p = occupied[t];
                    if (p === 0) continue;
                    if (p === piece &&
                        this.legalAttackerAt(occupied, square, t, piece, side, whiteKingSquare, blackKingSquare))
                        return { square: t, piece };
                    break;
                }
            }
        }

        const king = side > 0 ? Piece.WK : Piece.BK;
        list = Attack.KING_FROM[square];
        for (i = 0; i < list.length; i++) {
            if (occupied[list[i]] === king) {
                return { square: list[i], piece: king };
            }
        }

        return null;

    }

    static legalAttackerAt(
        occupied,
        targetSquare,
        fromSquare,
        piece,
        side,
        whiteKingSquare,
        blackKingSquare
    ) {

        return !this.exposesOwnKingToSlider(
            occupied,
            fromSquare,
            targetSquare,
            piece,
            side,
            whiteKingSquare,
            blackKingSquare
        );

    }

    static findPawnAttackers(occupied, square, side) {

        const offsets =
            side > 0
                ? [7, 9]
                : [-7, -9];

        const targetFile = square & 7;
        const pawn =
            side > 0
                ? Piece.WP
                : Piece.BP;

        const attackers = [];

        for (const offset of offsets) {

            const attackerSquare =
                square + offset;

            if (attackerSquare < 0 || attackerSquare > 63) {

                continue;

            }

            const attackerFile =
                attackerSquare & 7;

            if (Math.abs(attackerFile - targetFile) !== 1) {

                continue;

            }

            if (occupied[attackerSquare] === pawn) {

                attackers.push({
                    square: attackerSquare,
                    piece: pawn
                });

            }

        }

        return attackers;

    }

    static findKnightAttackers(occupied, square, side) {

        const startRank = square >> 3;
        const startFile = square & 7;
        const knight =
            side > 0
                ? Piece.WN
                : Piece.BN;

        const attackers = [];

        for (const offset of KNIGHT_OFFSETS) {

            const attackerSquare =
                square + offset;

            if (attackerSquare < 0 || attackerSquare > 63) {

                continue;

            }

            const attackerRank =
                attackerSquare >> 3;

            const attackerFile =
                attackerSquare & 7;

            if (Math.abs(attackerRank - startRank) > 2) {

                continue;

            }

            if (Math.abs(attackerFile - startFile) > 2) {

                continue;

            }

            if (occupied[attackerSquare] === knight) {

                attackers.push({
                    square: attackerSquare,
                    piece: knight
                });

            }

        }

        return attackers;

    }

    static findSlidingAttackers(

        occupied,

        square,

        side,

        directions,

        attackerPiece

    ) {

        const attackers = [];

        for (const direction of directions) {

            const attackerSquare =
                this.findRayAttacker(
                    occupied,
                    square,
                    direction,
                    attackerPiece
                );

            if (attackerSquare !== -1) {

                attackers.push({
                    square: attackerSquare,
                    piece: attackerPiece
                });

            }

        }

        return attackers;

    }

    static findQueenAttackers(occupied, square, side) {

        const queen =
            side > 0
                ? Piece.WQ
                : Piece.BQ;

        const attackers = [];

        for (const direction of [
            ...BISHOP_DIRECTIONS,
            ...ROOK_DIRECTIONS
        ]) {

            const attackerSquare =
                this.findRayAttacker(
                    occupied,
                    square,
                    direction,
                    queen
                );

            if (attackerSquare !== -1) {

                attackers.push({
                    square: attackerSquare,
                    piece: queen
                });

            }

        }

        return attackers;

    }

    static findRayAttacker(

        occupied,

        square,

        direction,

        attackerPiece

    ) {

        let current = square;

        while (true) {

            const previous =
                current;

            current += direction;

            if (current < 0 || current >= 64) {

                return -1;

            }

            if (!this.isStepLegal(
                previous,
                current,
                direction
            )) {

                return -1;

            }

            const piece =
                occupied[current];

            if (piece === Piece.EMPTY) {

                continue;

            }

            return piece === attackerPiece
                ? current
                : -1;

        }

    }

    static findKingAttackers(occupied, square, side) {

        const startRank = square >> 3;
        const startFile = square & 7;
        const king =
            side > 0
                ? Piece.WK
                : Piece.BK;

        const attackers = [];

        for (const offset of KING_OFFSETS) {

            const attackerSquare =
                square + offset;

            if (attackerSquare < 0 || attackerSquare > 63) {

                continue;

            }

            const attackerRank =
                attackerSquare >> 3;

            const attackerFile =
                attackerSquare & 7;

            if (Math.abs(attackerRank - startRank) > 1) {

                continue;

            }

            if (Math.abs(attackerFile - startFile) > 1) {

                continue;

            }

            if (occupied[attackerSquare] === king) {

                attackers.push({
                    square: attackerSquare,
                    piece: king
                });

            }

        }

        return attackers;

    }

    static isLegalExchangeAttacker(
        occupied,
        targetSquare,
        attacker,
        side,
        whiteKingSquare,
        blackKingSquare
    ) {

        if (Math.abs(attacker.piece) === 6) {

            return true;

        }

        return !this.exposesOwnKingToSlider(
            occupied,
            attacker.square,
            targetSquare,
            attacker.piece,
            side,
            whiteKingSquare,
            blackKingSquare
        );

    }

    static exposesOwnKingToSlider(
        occupied,
        fromSquare,
        targetSquare,
        piece,
        side,
        whiteKingSquare,
        blackKingSquare
    ) {

        const kingSquare =
            side > 0
                ? whiteKingSquare
                : blackKingSquare;

        if (kingSquare < 0) {

            return false;

        }

        const capturedPiece =
            occupied[targetSquare];

        occupied[fromSquare] = Piece.EMPTY;
        occupied[targetSquare] = piece;

        const exposed =
            this.kingExposedToSlider(
                occupied,
                kingSquare,
                side
            );

        occupied[fromSquare] = piece;
        occupied[targetSquare] = capturedPiece;

        return exposed;

    }

    static kingExposedToSlider(
        occupied,
        kingSquare,
        side
    ) {

        // First piece on each ray from the king: an enemy bishop or
        // queen on a diagonal, or rook or queen on a line, exposes it.
        const enemyBishop = side > 0 ? Piece.BB : Piece.WB;
        const enemyRook = side > 0 ? Piece.BR : Piece.WR;
        const enemyQueen = side > 0 ? Piece.BQ : Piece.WQ;
        const RAY = Attack.RAY;
        const base = kingSquare * 8;

        for (let d = 0; d < 8; d++) {
            const ray = RAY[base + d];
            const slider = d < 4 ? enemyBishop : enemyRook;
            for (let i = 0; i < ray.length; i++) {
                const p = occupied[ray[i]];
                if (p === 0) continue;
                if (p === slider || p === enemyQueen) return true;
                break;
            }
        }

        return false;

    }

    static isStepLegal(previous, current, direction) {

        const prevRank = previous >> 3;
        const prevFile = previous & 7;

        const currRank = current >> 3;
        const currFile = current & 7;

        switch (direction) {

            case -1:
                return (
                    currRank === prevRank &&
                    currFile === prevFile - 1
                );

            case 1:
                return (
                    currRank === prevRank &&
                    currFile === prevFile + 1
                );

            case -8:
                return (
                    currRank === prevRank - 1 &&
                    currFile === prevFile
                );

            case 8:
                return (
                    currRank === prevRank + 1 &&
                    currFile === prevFile
                );

            case -9:
                return (
                    currRank === prevRank - 1 &&
                    currFile === prevFile - 1
                );

            case -7:
                return (
                    currRank === prevRank - 1 &&
                    currFile === prevFile + 1
                );

            case 7:
                return (
                    currRank === prevRank + 1 &&
                    currFile === prevFile - 1
                );

            case 9:
                return (
                    currRank === prevRank + 1 &&
                    currFile === prevFile + 1
                );

            default:
                return false;

        }

    }

    static pieceValue(piece) {

        return PieceValue[Math.abs(piece)] || 0;

    }

}
