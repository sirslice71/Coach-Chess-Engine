//==================================================
// attack.js
//==================================================

import { Piece } from "../core/piece.js";
import EngineDebug from "../dev/enginedebug.js";

export default class Attack {

    //------------------------------------------
    // Direction Tables
    //------------------------------------------

    static KNIGHT = [
        -17,-15,-10,-6,
          6, 10, 15,17
    ];

    static KING = [
        -9,-8,-7,
        -1,   1,
         7, 8, 9
    ];

    static BISHOP = [
        -9,-7,7,9
    ];

    static ROOK = [
        -8,-1,1,8
    ];

    //------------------------------------------
    // Static attacker/offset tables
    //
    // These used to be rebuilt as fresh array literals on
    // EVERY pawn()/bishop()/rook() call. Attack detection is
    // the hottest code in the engine (rayAttack alone measured
    // 14% of search time, with the garbage collector at ~8%),
    // so per-call allocations here were pure churn. Hoisting
    // them is behavior-identical.
    //------------------------------------------

    static PAWN_OFFSETS_WHITE = [7, 9];

    static PAWN_OFFSETS_BLACK = [-7, -9];

    static DIAGONAL_WHITE = [Piece.WB, Piece.WQ];

    static DIAGONAL_BLACK = [Piece.BB, Piece.BQ];

    static STRAIGHT_WHITE = [Piece.WR, Piece.WQ];

    static STRAIGHT_BLACK = [Piece.BR, Piece.BQ];

    //------------------------------------------

    //------------------------------------------
    // Precomputed attack geometry (built once at module load).
    // RAY[(sq * 8 + d)] lists the squares from sq outward in
    // direction d until the board edge (d 0-3 diagonal, 4-7
    // straight). KNIGHT_FROM / KING_FROM list the squares a
    // knight/king would have to stand on to attack sq;
    // PAWN_FROM_WHITE/BLACK likewise for pawns. Pure geometry --
    // the same squares the original per-step edge checks visit.
    //------------------------------------------

    static buildTables() {

        const onBoard = (r, f) => r >= 0 && r < 8 && f >= 0 && f < 8;
        const dirs = [[-1,-1],[-1,1],[1,-1],[1,1],[-1,0],[0,-1],[0,1],[1,0]];

        this.RAY = new Array(64 * 8);
        this.KNIGHT_FROM = new Array(64);
        this.KING_FROM = new Array(64);
        this.PAWN_FROM_WHITE = new Array(64);
        this.PAWN_FROM_BLACK = new Array(64);

        for (let sq = 0; sq < 64; sq++) {
            const r = sq >> 3, f = sq & 7;
            for (let d = 0; d < 8; d++) {
                const list = [];
                let rr = r + dirs[d][0], ff = f + dirs[d][1];
                while (onBoard(rr, ff)) {
                    list.push(rr * 8 + ff);
                    rr += dirs[d][0]; ff += dirs[d][1];
                }
                this.RAY[sq * 8 + d] = Int8Array.from(list);
            }
            const kn = [], kg = [];
            for (const [dr, df] of [[-2,-1],[-2,1],[-1,-2],[-1,2],[1,-2],[1,2],[2,-1],[2,1]])
                if (onBoard(r + dr, f + df)) kn.push((r + dr) * 8 + f + df);
            for (const [dr, df] of dirs)
                if (onBoard(r + dr, f + df)) kg.push((r + dr) * 8 + f + df);
            this.KNIGHT_FROM[sq] = Int8Array.from(kn);
            this.KING_FROM[sq] = Int8Array.from(kg);
            // white pawns attack toward lower indices (a8 = 0), so a
            // white attacker sits one rank "below" (index + 7 / + 9)
            const pw = [], pb = [];
            for (const df of [-1, 1]) {
                if (onBoard(r + 1, f + df)) pw.push((r + 1) * 8 + f + df);
                if (onBoard(r - 1, f + df)) pb.push((r - 1) * 8 + f + df);
            }
            this.PAWN_FROM_WHITE[sq] = Int8Array.from(pw);
            this.PAWN_FROM_BLACK[sq] = Int8Array.from(pb);
        }

    }

    static isSquareAttacked(board, square, byWhite) {

        if (!(square >= 0 && square < 64)) {
            return this.isSquareAttackedScan(board, square, byWhite);
        }

        const sq = board.squares;
        let list, i;

        if (byWhite) {
            list = this.PAWN_FROM_WHITE[square];
            for (i = 0; i < list.length; i++) if (sq[list[i]] === 1) return true;
            list = this.KNIGHT_FROM[square];
            for (i = 0; i < list.length; i++) if (sq[list[i]] === 2) return true;
        }
        else {
            list = this.PAWN_FROM_BLACK[square];
            for (i = 0; i < list.length; i++) if (sq[list[i]] === -1) return true;
            list = this.KNIGHT_FROM[square];
            for (i = 0; i < list.length; i++) if (sq[list[i]] === -2) return true;
        }

        // sliders: diagonal (bishop 3 / queen 5), straight (rook 4 / queen 5).
        // Rays of a kind are skipped when the side has no piece that
        // could attack along them (piece lists mirror board.squares).
        const RAY = this.RAY;
        const base = square * 8;
        const own = byWhite ? board.whitePieces : board.blackPieces;
        const queens = own.queens.length;
        const d0 = (queens + own.bishops.length) > 0 ? 0 : 4;
        const d1 = (queens + own.rooks.length) > 0 ? 8 : 4;

        for (let d = d0; d < d1; d++) {
            const ray = RAY[base + d];
            for (i = 0; i < ray.length; i++) {
                const piece = sq[ray[i]];
                if (piece === 0) continue;
                if (byWhite ? piece > 0 : piece < 0) {
                    const t = piece > 0 ? piece : -piece;
                    if (t === 5 || t === (d < 4 ? 3 : 4)) return true;
                }
                break;
            }
        }

        list = this.KING_FROM[square];
        const king = byWhite ? 6 : -6;
        for (i = 0; i < list.length; i++) if (sq[list[i]] === king) return true;

        return false;

    }

    // Original scan-based implementation, kept for off-board
    // squares (exact legacy behaviour) and debugging.
    static isSquareAttackedScan(board, square, byWhite) {

        if (this.pawn(board, square, byWhite))
            return true;

        if (this.knight(board, square, byWhite))
            return true;

        //----------------------------------
        // Queens are already covered: bishop() scans the
        // diagonals for [bishop, queen] and rook() scans the
        // files/ranks for [rook, queen]. The old extra
        // this.queen() call here re-ran BOTH slider scans a
        // second time for every non-attacked square -- pure
        // duplicate work that roughly doubled the cost of the
        // hottest function in the engine. queen() itself is
        // kept for debug use.
        //----------------------------------

        if (this.bishop(board, square, byWhite))
            return true;

        if (this.rook(board, square, byWhite))
            return true;

        if (this.king(board, square, byWhite))
            return true;

        return false;

    }

    static attackCount(board, square, byWhite) {

        let count = 0;

        // TODO:
        // Count pawn attacks
        // Count knight attacks
        // Count bishop attacks
        // Count rook attacks
        // Count queen attacks
        // Count king attacks

        return count;

    }    

    //------------------------------------------

    static pawn(board,square,byWhite){

        const offsets =
            byWhite
                ? this.PAWN_OFFSETS_WHITE
                : this.PAWN_OFFSETS_BLACK;

        const file = square & 7;

        for(const offset of offsets){

            const target = square + offset;

            if(target < 0 || target > 63)
                continue;

            const targetFile = target & 7;

            if(Math.abs(targetFile-file)!==1)
                continue;

            const piece = board.pieceAt(target);

            if(byWhite){

                if(piece===Piece.WP)
                    return true;

            }else{

                if(piece===Piece.BP)
                    return true;

            }

        }

        return false;

    }

    //------------------------------------------

    static knight(board,square,byWhite){

        const rank = square >> 3;
        const file = square & 7;

        for(const offset of this.KNIGHT){

            const target = square + offset;

            if(target<0 || target>63)
                continue;

            const tr = target >> 3;
            const tf = target & 7;

            if(Math.abs(tr-rank)>2)
                continue;

            if(Math.abs(tf-file)>2)
                continue;

            const piece = board.pieceAt(target);

            if(byWhite){

                if(piece===Piece.WN)
                    return true;

            }else{

                if(piece===Piece.BN)
                    return true;

            }

        }

        return false;

    }

    //------------------------------------------
    // TODO
    //------------------------------------------

    static bishop(board, square, byWhite) {

        return this.rayAttack(

            board,

            square,

            this.BISHOP,

            this.DIAGONAL_WHITE,

            this.DIAGONAL_BLACK,

            byWhite

        );

    }

    static rook(board, square, byWhite) {

        return this.rayAttack(

            board,

            square,

            this.ROOK,

            this.STRAIGHT_WHITE,

            this.STRAIGHT_BLACK,

            byWhite

        );

    }

    static queen(board, square, byWhite) {

        return (

            this.bishop(board, square, byWhite) ||

            this.rook(board, square, byWhite)

        );

    }

    static king(board, square, byWhite) {

        const rank = square >> 3;
        const file = square & 7;

        for (const offset of this.KING) {

            const target = square + offset;

            if (target < 0 || target > 63)
                continue;

            const tr = target >> 3;
            const tf = target & 7;

            if (Math.abs(tr - rank) > 1)
                continue;

            if (Math.abs(tf - file) > 1)
                continue;

            const piece = board.pieceAt(target);

            if (byWhite) {

                if (piece === Piece.WK)
                    return true;

            } else {

                if (piece === Piece.BK)
                    return true;

            }

        }

        return false;

    }

    static rayAttack(board, square, directions, whitePieces, blackPieces, byWhite) {

        for (const direction of directions) {

            let current = square;

            while (true) {

                const previous = current;

                current += direction;

                if (current < 0 || current >= 64)
                    break;

                const prevRank = previous >> 3;
                const prevFile = previous & 7;

                const currRank = current >> 3;
                const currFile = current & 7;

                const rankDiff = currRank - prevRank;
                const fileDiff = currFile - prevFile;

                switch (direction) {

                    case -1:
                        if (!(currRank === prevRank &&
                            currFile === prevFile - 1))
                            current = -1;
                        break;

                    case 1:
                        if (!(currRank === prevRank &&
                            currFile === prevFile + 1))
                            current = -1;
                        break;

                    case -8:
                        if (!(currRank === prevRank - 1 &&
                            currFile === prevFile))
                            current = -1;
                        break;

                    case 8:
                        if (!(currRank === prevRank + 1 &&
                            currFile === prevFile))
                            current = -1;
                        break;

                    case -9:
                        if (!(currRank === prevRank - 1 &&
                            currFile === prevFile - 1))
                            current = -1;
                        break;

                    case -7:
                        if (!(currRank === prevRank - 1 &&
                            currFile === prevFile + 1))
                            current = -1;
                        break;

                    case 7:
                        if (!(currRank === prevRank + 1 &&
                            currFile === prevFile - 1))
                            current = -1;
                        break;

                    case 9:
                        if (!(currRank === prevRank + 1 &&
                            currFile === prevFile + 1))
                            current = -1;
                        break;

                }

                if (current === -1)
                    break;

                const piece = board.pieceAt(current);

                if (piece === Piece.EMPTY)
                    continue;

                if (byWhite) {

                    if (whitePieces.includes(piece))
                        return true;

                } else {

                    if (blackPieces.includes(piece))
                        return true;

                }

                break;

            }

        }

        return false;

    }

    static debug(board, square, byWhite) {

        EngineDebug.attackSummary(
            board,
            square,
            byWhite,
            this
        );

    }

}

Attack.buildTables();
