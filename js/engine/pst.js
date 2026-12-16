//==================================================
// Piece Square Tables
//==================================================

export const PawnTable = [
  0,   0,   0,   0,   0,   0,   0,   0,
 50,  50,  50,  50,  50,  50,  50,  50,
 11,  11,  21,  31,  31,  20,  10,  10,
  7,   7,  10,  25,  22,  10,   4,   4,
 -3,  -2,  -2,   3,   2,  -3,  -6, -11,
 -1,  -7,  -3,   1,   4,  -9,   5,   4,
 -3,  -5,  -3, -11,  -4,  13,   5,   1,
  0,   0,   0,   0,   0,   0,   0,   0

];

export const PawnEndGameTable = [
  0,   0,   0,   0,   0,   0,   0,   0,
 50,  50,  49,  49,  49,  49,  50,  50,
 13,  11,  20,  29,  29,  19,  10,  11,
  8,   5,   9,  19,  18,   7,   4,   4,
  2,   0,  -2,   8,   9,  -3,  -1,  -1,
  0,  -6,  -8,   1,   0,  -6,  -6,   1,
  3,   4,   8, -18, -15,   8,   2,   0,
  0,   0,   0,   0,   0,   0,   0,   0

];

// PeSTO endgame tables equal the middlegame tables for every piece
// except the king: only the king table changes shape in the endgame.
// The EG tables below therefore start as copies of the MG tables; the
// taper machinery (and the Texel tuner) can move them apart later.

export const KnightTable = [
-50, -20, -30, -29, -29, -29, -29, -50,
-39, -20,   0,   7,   5,   0, -20, -38,
-29,   4,   5,  16,  16,  12,   6, -30,
-29,   0,  14,  18,  19,  14,   0, -29,
-29,   4,  14,  20,  17,  15,   2, -30,
-30,   0,  10,  15,  16,  10,   0, -30,
-40, -20,   0,   0,   0,   0, -20, -40,
-50, -40, -30, -30, -30, -30, -40, -50

];

export const KnightEndGameTable = [
-50, -36, -30, -29, -30, -29, -37, -50,
-40, -20,   0,   5,   5,   0, -20, -39,
-30,   5,   8,  15,  15,   8,   5, -30,
-29,   0,  15,  20,  19,  15,   0, -29,
-30,   5,  15,  20,  19,  15,   5, -30,
-30,   0,  10,  15,  15,  10,   0, -30,
-40, -20,   0,   0,   0,   0, -20, -40,
-50, -40, -30, -30, -30, -30, -40, -50

];

export const BishopTable = [
-20, -10,  11,  -9,  -9,  -5, -10, -20,
-10,  10,   1,  -1,   6,   0,  22, -10,
 -9,  10,  10,   5,   6,  11,   9,  -9,
-10,   0,   5,  10,  10,   3,   0, -11,
-10,   2,   4,  10,  10,   5,   2, -10,
-10,   0,   5,  10,  10,   5,   0,  -9,
-11,   0,   0,   0,   0,   0,   0, -11,
-20, -10, -10, -10, -10, -10, -10, -20

];

export const BishopEndGameTable = [
-20, -10,  -4,  -9,  -9,  -6, -10, -20,
-10,   5,   0,   0,   1,   0,   7, -10,
-10,  10,  10,   9,  10,  10,  10, -10,
-10,   0,   9,  10,   9,   9,   0, -10,
-10,   5,   5,  10,  10,   4,   4, -10,
-10,   0,   5,  10,  10,   5,   0, -10,
-10,   0,   0,   0,   0,   0,   0, -11,
-20, -10, -10, -10, -10, -10, -10, -20

];

export const RookTable = [
 -6,   0,   4,   6,   6,   5,  -1,  -6,
 -5,   0,   0,   0,   0,   0,   0,  -5,
 -5,   0,   0,   0,   0,   0,   0,  -5,
 -5,   0,   0,   0,   0,   0,   0,  -5,
 -5,   0,   0,   0,   0,   0,   0,  -5,
 -5,   0,   0,   0,   0,   0,   0,  -5,
  5,   9,  10,  10,  10,  10,  10,   5,
  0,   0,   0,   0,   0,   0,   0,   0

];

export const RookEndGameTable = [
  0,   0,   1,   5,   4,   0,   0,   0,
 -5,   0,   0,   0,   0,   0,   0,  -5,
 -5,   0,   0,   0,   0,   0,   0,  -5,
 -4,   0,   0,   0,   0,   0,   0,  -5,
 -4,   0,   1,   0,   0,   0,   0,  -5,
 -4,   1,   0,   1,   0,   0,   0,  -5,
  4,  10,   9,  10,  10,  10,  10,   5,
  1,   1,   1,   0,   1,   0,   0,   0

];

export const QueenTable = [
-19, -10,  -8,  10,  -4, -10, -10, -20,
-10,   0,   0,   2,   4,   1,   0, -10,
-10,   0,   4,   2,   4,   4,   0, -10,
 -6,   0,   4,   2,   4,   4,   0,  -5,
  0,  -1,   5,   4,   4,   5,   0,  -5,
-10,   5,   4,   5,   5,   5,   0,  -9,
-11,  -4,   5,   0,   0,   0,   0, -10,
-20, -10, -10,  -5,  -5, -10, -10, -20

];

export const QueenEndGameTable = [
-19, -10, -10,  -3,  -5, -10, -10, -20,
-10,   0,   0,   0,   1,   0,   0, -10,
-10,   0,   5,   5,   5,   5,   0, -10,
 -5,   0,   5,   5,   5,   5,   0,  -5,
  0,   0,   5,   5,   5,   5,   0,  -5,
-10,   5,   5,   5,   5,   5,   0, -10,
-10,   0,   5,   0,   0,   0,   0, -10,
-20, -10, -10,  -5,  -5, -10, -10, -20

];

export const KingMiddleGameTable = [
-30, -36, -43, -50, -60, -38, -57, -21,
-30, -40, -39, -51, -49, -37, -33, -25,
-30, -40, -40, -50, -50, -40, -40, -30,
-30, -40, -40, -50, -50, -40, -40, -30,
-20, -30, -30, -40, -40, -30, -30, -20,
-10, -20, -20, -20, -20, -20, -20, -10,
 20,  20,   0,   0,   0,   0,  20,  20,
 20,  30,  10,   0,   0,  10,  30,  20

];

export const KingEndGameTable = [
-50, -39, -31, -19, -22, -28, -51, -48,
-30, -19,  -8,   2,   3,  -6, -14, -29,
-30, -10,  19,  29,  29,  19,  -8, -29,
-30, -10,  29,  39,  38,  29, -10, -30,
-30, -10,  29,  39,  38,  29,  -9, -29,
-30, -10,  19,  29,  29,  20,  -9, -30,
-30, -30,   0,   0,   0,   0, -30, -30,
-50, -30, -30, -30, -30, -30, -30, -50

];



export function mirror(square){

    return square ^ 56;

}

// Blend a middlegame/endgame pair by game phase (24 = opening, 0 =
// bare-king endgame), the same blend the king tables already used.
// With mg === eg this returns mg exactly (integer arithmetic), so a
// taper over identical tables is an exact no-op.

export function taper(mgValue, egValue, phase){

    return Math.round(

        (mgValue * phase +

        egValue * (24 - phase))

        / 24

    );

}
//----------------------------------
// Incremental piece-square sums (C2, sum-then-taper since the Texel step)
//
// PSQ_MG / PSQ_EG[(piece + 6) * 64 + square] hold each piece's
// White-relative table value (Black entries negated), kings included,
// using the same indexing as before (White pawns by square, other White
// pieces by mirror(square); Black the other way round). The board keeps
// running sums through addPiece/removePiece and the evaluation tapers
// the two sums ONCE: taperSym(psqMG, psqEG, phase). (Before the Texel
// step every piece was tapered and rounded individually; the linear
// tuner models the un-rounded blend, which is what this computes.)
// Call rebuildPsq() and board.recomputePsq() after changing a table at
// runtime.
//----------------------------------

export const PSQ_MG = new Int32Array(13 * 64);
export const PSQ_EG = new Int32Array(13 * 64);

// Game-phase weight per piece code (index piece + 6): N/B 1, R 2, Q 4.
export const PHASE_WEIGHT = new Int8Array([0, 4, 2, 1, 1, 0, 0, 0, 1, 1, 2, 4, 0]);

// Blend with rounding half away from zero, so a position and its colour
// flip score exactly opposite.
export function taperSym(mgValue, egValue, phase) {

    const x = (mgValue * phase + egValue * (24 - phase)) / 24;

    return x < 0 ? -Math.round(-x) : Math.round(x);

}

export function rebuildPsq() {

    const pairs = [
        [1, PawnTable, PawnEndGameTable, false],
        [2, KnightTable, KnightEndGameTable, true],
        [3, BishopTable, BishopEndGameTable, true],
        [4, RookTable, RookEndGameTable, true],
        [5, QueenTable, QueenEndGameTable, true],
        [6, KingMiddleGameTable, KingEndGameTable, true]
    ];

    PSQ_MG.fill(0);
    PSQ_EG.fill(0);

    for (const [type, mg, eg, whiteMirrored] of pairs) {

        for (let sq = 0; sq < 64; sq++) {

            const w = whiteMirrored ? mirror(sq) : sq;
            const b = whiteMirrored ? sq : mirror(sq);

            PSQ_MG[(type + 6) * 64 + sq] = mg[w];
            PSQ_EG[(type + 6) * 64 + sq] = eg[w];
            PSQ_MG[(-type + 6) * 64 + sq] = -mg[b];
            PSQ_EG[(-type + 6) * 64 + sq] = -eg[b];

        }

    }

}

rebuildPsq();
