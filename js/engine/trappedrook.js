//======================================
// trappedrook.js
//======================================
//
// Trapped-rook penalty (trappedrook step, 2026-12-10).
//
// A rook with almost no squares, boxed in on the same wing as its own
// king while that king sits on its first or second rank (king file
// between the rook and the centre - the Stockfish geometry
// (kf < e) == (rf < kf)), is nearly dead weight. Coach had no rook
// mobility term and no trapped-rook term, so a rook buried behind a
// walked king (e.g. ...Kd8 ...Kc8 with the a8 rook) scored the same as
// an active one and Coach never planned to free it.
//
// Penalty (tapered MG -> EG by game phase): base when the side still
// has a castling right, doubled when it has none (the king can no
// longer castle the rook out). No penalty while the king stands on its
// home square and still has the castling right on the rook's wing:
// castling frees that rook.
//
// Self-contained (own mobility count) so it does not depend on the
// evalblock rook-mobility term; it only counts when the cheap king/rook
// geometry test passes, which is rare outside the opening.
//
// COACH_TRAPPED_ROOK=0 restores the old evaluation exactly.
// COACH_TRAPPED_ROOK_MG / _EG / _MOB tune (defaults below).

const ENV =
    (typeof process !== "undefined" && process.env) ? process.env : {};

function envNum(name, fallback) {
    const v = ENV[name];
    if (v === undefined || v === "") return fallback;
    const n = Number(v);
    return Number.isFinite(n) ? n : fallback;
}

export const TRAPPED_ROOK_ON = ENV.COACH_TRAPPED_ROOK !== "0";
export const TRAPPED_ROOK_MG = envNum("COACH_TRAPPED_ROOK_MG", 52);
export const TRAPPED_ROOK_EG = envNum("COACH_TRAPPED_ROOK_EG", 10);
export const TRAPPED_ROOK_MAX_MOB = envNum("COACH_TRAPPED_ROOK_MOB", 3);

const ROOK_DIRS = [[1, 0], [-1, 0], [0, 1], [0, -1]];

// Pseudo-legal rook destinations: empty squares and enemy-occupied
// squares, stopping at the first piece. Stops counting past `limit`.
function rookMobility(squares, square, white, limit) {
    const rank = square >> 3;
    const file = square & 7;
    let n = 0;
    for (const [dr, df] of ROOK_DIRS) {
        let r = rank + dr, f = file + df;
        while (r >= 0 && r <= 7 && f >= 0 && f <= 7) {
            const p = squares[r * 8 + f];
            if (p === 0) {
                n++;
            } else {
                if (white ? p < 0 : p > 0) n++;
                break;
            }
            if (n > limit) return n;
            r += dr; f += df;
        }
        if (n > limit) return n;
    }
    return n;
}

// Squares: index 0 = a8, 63 = h1 (rank index 0 is Black's back rank).
function sidePenaltyUnits(board, white) {
    const king = white ? board.whiteKing : board.blackKing;
    if (king === undefined || king < 0) return 0;
    const kRank = king >> 3;
    // relative rank: 0 = own back rank, 1 = own second rank
    const kRel = white ? 7 - kRank : kRank;
    if (kRel > 1) return 0;
    const kf = king & 7;
    const rooks = white ? board.whitePieces.rooks : board.blackPieces.rooks;
    if (rooks.length === 0) return 0;
    const cr = board.castlingRights || {};
    const ks = white ? cr.whiteKingSide : cr.blackKingSide;
    const qs = white ? cr.whiteQueenSide : cr.blackQueenSide;
    const home = white ? 60 : 4; // e1 / e8
    let units = 0;
    for (const rq of rooks) {
        const rf = rq & 7;
        if ((kf < 4) !== (rf < kf)) continue;
        if (rf === kf) continue;
        const rRel = white ? 7 - (rq >> 3) : (rq >> 3);
        if (rRel > 1) continue;
        // Castling still frees this rook - but castling moves only the
        // home-corner rook (h1/a1, h8/a8), not a second rook on that wing
        // (Codex review 2, 2026-12-14).
        const castleRook = rf > kf ? home + 3 : home - 4;
        if (king === home && rq === castleRook && (rf > kf ? ks : qs)) continue;
        if (rookMobility(board.squares, rq, white, TRAPPED_ROOK_MAX_MOB) >
            TRAPPED_ROOK_MAX_MOB) continue;
        units += (ks || qs) ? 1 : 2;
    }
    return units;
}

// White-minus-Black score contribution (<= 0 when only White is trapped).
// phase: 24 = full material (MG), 0 = bare kings (EG).
export function trappedRookScore(board, phase) {
    if (!TRAPPED_ROOK_ON) return 0;
    const w = sidePenaltyUnits(board, true);
    const b = sidePenaltyUnits(board, false);
    if (w === b) return 0;
    const per = (TRAPPED_ROOK_MG * phase + TRAPPED_ROOK_EG * (24 - phase)) / 24;
    const d = (b - w) * per;
    return d < 0 ? -Math.round(-d) : Math.round(d);
}
