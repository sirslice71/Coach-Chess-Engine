//======================================
// evalconstants.js
//======================================

export const Eval = Object.freeze({

    //----------------------------------
    // Opening
    //----------------------------------

    DEVELOP_MINOR: 10,

    PREMATURE_KNIGHT: 8,

    DEVELOPMENT_COMPLETE: 20,

    //----------------------------------
    // Opening Principles
    //----------------------------------

    QUEEN_DISCIPLINE: -18,

    EARLY_ROOK: -15,

    CONNECTED_ROOKS: 15,

    CENTER_PAWN: 16,

    //----------------------------------
    // King
    //----------------------------------

    CASTLING_PARTIAL: -4,

    CASTLING_READY: -8,

    CASTLING_COMPLETE: 18,

    CASTLING_ABORTED: -60,

    KING_SHIELD_ADVANCED: -3,

    KING_SHIELD_MISSING: -6,

    KING_EXPOSED: -70,

    CENTER_FILE_SEMI_OPEN: -4,

    CENTER_FILE_OPEN: -8,

    //----------------------------------
    // King safety: attack units (idea 8,
    // reworked for EVAL_GAPS candidate #3)
    //
    // Attacker weights: N 2, B 2, R 3, Q 5.
    // KING_ATTACK_TABLE is indexed by the summed
    // weight of distinct enemy pieces attacking
    // the king zone. A single attacker counts at
    // KING_ATTACK_SINGLE_SCALE of the table
    // value. PAWN_STORM_BY_ADVANCEMENT is indexed
    // by how far an enemy pawn on the king's file
    // (or an adjacent file) has advanced from
    // its starting rank.
    //
    // KING_ATTACK_MG/EG and KING_EXPOSURE_MG/EG
    // are the taper scalars for the attack and
    // exposure parts of the safety term (hand-set
    // 1: no phase scaling at all -- the old
    // phase/24 scaling and the phase<8 gate are
    // gone, so the term fires in the endgame).
    // Texel tune on 544,740 quiet Zurichess
    // positions wanted all four at 0 (held-out
    // MSE 0.06859 -> 0.06710 for deleting the
    // term; unconstrained optimum 0/0/-1/0 at
    // 0.06703): on quiet positions the term adds
    // nothing, because the quiet filter removes
    // the tactical positions where king danger
    // matters. The hand-set values are committed
    // instead and the SPRT is the arbiter; see
    // LEG2_LOG "ksafety".
    // ksafety0 (Craig, 2026-12-08): the CCRL review
    // found the hand-set 1/1/1/1 term moves eval the
    // wrong way after Coach's blunders more often than
    // the right way (326 vs 238 of 1,084), so this
    // step tests the deletion (all four scalars 0).
    //----------------------------------

    KING_ATTACK_MG: 0,

    KING_ATTACK_EG: 0,

    KING_EXPOSURE_MG: 0,

    KING_EXPOSURE_EG: 0,

    KING_ATTACK_SINGLE_SCALE: 0.5,

    KING_ATTACK_TABLE: [
        0, 0, 0, 5, 10, 18, 30, 45, 65, 90,
        120, 155, 195, 240, 290, 345, 405, 470
    ],

    KING_ATTACK_PER_SQUARE: 2,

    PAWN_STORM_BY_ADVANCEMENT: [0, 0, 6, 12, 20, 30],

    ROOK_OPEN_FILE: 8,

    ROOK_HALF_OPEN_FILE: 4,

    KING_BLOCKS_ROOK: -12,

    //----------------------------------
    // Mobility
    //----------------------------------

    KNIGHT_MOBILITY: 4,

    BISHOP_MOBILITY: 4,

    ROOK_MOBILITY: 4,

    QUEEN_MOBILITY: 4,

    //----------------------------------
    // Bishop pair (idea 7, tapered)
    //----------------------------------

    BISHOP_PAIR_MG: 45,

    BISHOP_PAIR_EG: 54,

    //----------------------------------
    // Rook activity (idea 7)
    //----------------------------------

    ROOK_ON_SEVENTH: 16,
    // Idea 20: threats + outposts (start values; Texel-tunable)
    THREAT_PAWN_ON_MINOR: 32,
    THREAT_PAWN_ON_ROOK: 43,
    THREAT_PAWN_ON_QUEEN: 48,
    KNIGHT_OUTPOST: 21,
    BISHOP_OUTPOST: 10,

    ROOK_BEHIND_PASSER: 7,

    //----------------------------------
    // Threats
    //----------------------------------

    HANGING_KNIGHT: -10,

    HANGING_BISHOP: -10,

    HANGING_ROOK: -16,

    HANGING_QUEEN: -24,

    //----------------------------------
    // Pawn Structure
    //----------------------------------

    PASSED_PAWN: 25,

    CONNECTED_PAWN: 8,

    ISOLATED_PAWN: -12,

    DOUBLED_PAWN: -10,

    //----------------------------------
    // Passed Pawn Advancement (v1)
    //
    // Indexed by own-perspective advancement:
    // 2 = starting rank, 7 = one step from
    // promotion. Indices 0-1 are unused (a real
    // pawn is never on rank 1 or on its own
    // back rank as a pawn). MG values are kept
    // modest on purpose so Coach does not shove
    // random pawns in the middlegame; EG values
    // scale up sharply so advanced passed pawns
    // create real promotion urgency once material
    // thins out. Tapered between the two by the
    // same phase blend already used for the King
    // piece-square tables.
    //----------------------------------

    PASSED_PAWN_BY_RANK_MG: [0, 0, 4, 6, 10, 16, 26, 40],

    PASSED_PAWN_BY_RANK_EG: [0, 0, 10, 18, 30, 50, 90, 140],

    PROMOTION_DANGER_BY_RANK_MG: [0, 0, 0, 0, 0, 12, 28, 52],

    PROMOTION_DANGER_BY_RANK_EG: [0, 0, 0, 0, 0, 20, 42, 80],

    PROMOTION_PATH_CLEAR: 5,

    PROMOTION_FRONT_CONTROL: 8,

    PROMOTION_SQUARE_CONTROL: 10,

    PROMOTION_FRONT_CONTESTED: -4,

    PROMOTION_SQUARE_CONTESTED: -8,

    PROMOTION_ENEMY_KING_NEAR: -8,

    PROMOTION_ENEMY_KNIGHT_OFFSIDE: 16,

    STOPPER_BLOCKADE: 30,

    STOPPER_FRONT_CONTROL: 40,

    STOPPER_SECOND_CONTROL: 24,

    STOPPER_ATTACKS_PAWN: 18,

    STOPPER_HEAVY_SETUP: 12,

    STOPPER_FAKE_PROMOTION_CONTROL: 52,

    CONNECTED_PASSED_PAWN: 12,

    PROTECTED_PASSED_PAWN: 10,

    KING_SUPPORTS_PASSED_PAWN: 18,

    PASSED_PAWN_BLOCKED: -10,

    PASSED_PAWN_BLOCKED_BY_KING: -18,

    //----------------------------------
    // Passed Pawn Advancement, Endgame (EVAL_GAPS candidate #4)
    //
    // The v1 by-rank table (above) already grows with advancement,
    // but the blunder analysis shows advanced passers are still
    // undervalued in endgames: in 13/100 endgame blunders Stockfish
    // rates the mover >=150 cp better than Coach while Coach's
    // passed-pawn term is >=30 cp (e.g. a 6th-rank passer: Coach
    // +173 vs Stockfish +439). These two terms price what the
    // table misses, and both are Texel-tunable (taperSym over the
    // already-multiplied totals, one rounding, so the linear Texel
    // model reproduces them to 0.5 cp -- same pattern as king
    // safety / king flight).
    //
    // ADVANCE: per extra rank of advancement beyond the starting
    // rank (advancement - 2), so a 7th-rank passer earns 5x the
    // per-rank value and a 2nd-rank passer earns nothing. MG
    // starts at 0: middlegame advancement is already priced by
    // the table, and the finding is endgame-specific.
    //
    // DISTANT_KING: per square of Chebyshev distance from the
    // defending king to the promotion square beyond
    // DISTANT_KING_FREE. A king that has to walk across the
    // board cannot stop the pawn; a king already on top of the
    // promotion square earns no bonus (the near-king discount
    // already lives in promotionDanger).
    //----------------------------------

    PASSED_PAWN_ADVANCE_MG: 0,

    PASSED_PAWN_ADVANCE_EG: 8,

    PASSED_PAWN_DISTANT_KING_MG: 0,

    PASSED_PAWN_DISTANT_KING_EG: 8,

    PASSED_PAWN_DISTANT_KING_FREE: 2,

    //----------------------------------
    // Rook Behind Passed Pawn, Endgame Extra (EVAL_GAPS #4)
    //
    // ROOK_BEHIND_PASSER (idea 7, Texel-tuned to 7) is a single
    // constant, but a rook behind a passer is worth much more in
    // the endgame than in the middlegame -- the classic rook-
    // ending factor. This extra is added per rook behind a passer,
    // scaled by the endgame weight, so the endgame total is 14
    // against the middlegame 7 at the hand-set start values.
    // Texel-tunable (feature = rook-behind count, EG-weighted).
    //----------------------------------

    ROOK_BEHIND_PASSER_EG_EXTRA: 7,

    //----------------------------------
    // Lone Runner Damping (v1 rook-ending guard)
    //
    // A far-advanced passed pawn is only as good as its
    // escort. When such a pawn has run deep (own-perspective
    // advancement >= LONE_RUNNER_MIN_ADVANCEMENT) but its own
    // king is not near it, no friendly pawn defends it, and it
    // has no connected passer -- while the enemy still has a
    // rook in a low-piece (rook) ending -- it is frequently
    // rounded up before it can promote. Damp the raw
    // advancement bonus a little, scaled by how far it has run
    // (advancement - 5) and by how deep into the endgame we
    // are, so Coach stops over-valuing shoving such a pawn onto
    // squares where it simply gets caught.
    //
    // Deliberately small: it must NOT stop Coach from escorting
    // or promoting genuinely supported/winning passers -- those
    // are excluded by the king-support, connected, and
    // pawn-defence conditions above.
    //----------------------------------

    LONE_RUNNER_ENDGAME: -12,

    LONE_RUNNER_MIN_ADVANCEMENT: 6,

    LONE_RUNNER_PHASE_MAX: 10,

    //----------------------------------
    // Lone-King Mop-Up (KX vs K conversion)
    //
    // Applies ONLY when one side has a completely bare king
    // (no pawns, no pieces) and the other side has at least a
    // rook or a queen (guaranteed mating material). In that
    // situation the winning side's remaining task is purely a
    // mating net: drive the bare king toward the edge/corner
    // and bring the attacking king up. Without this term the
    // evaluation is essentially material +/- PST there, the
    // king-safety term is switched off at low game phase, and
    // the bare king even collects the KingEndGameTable
    // centralization bonus -- so nothing tells the search that
    // confining the king and closing the king distance is
    // progress, and pawn-push bonuses win every move choice
    // (diagnosed on 8/8/8/p4q2/2K5/8/k7/8 b and the other
    // K+Q vs K conversion FENs from game 1).
    //
    // Classic two-factor mop-up shape:
    //   EDGE  * centerManhattanDistance2(bareKing)   (2..14)
    //   CLOSE * (14 - kingManhattanDistance)         (0..12)
    //
    // centerManhattanDistance2 is doubled (integer) center
    // distance. Maximum contribution with the values below is
    // 14*4 + 12*8 = 152cp: decisive between quiet moves, small
    // against material. Inactive the moment the weaker side
    // has any pawn or piece, so it cannot distort ordinary
    // endgames (including all K+P races) or middlegames.
    //----------------------------------

    MOPUP_EDGE: 4,

    MOPUP_CLOSE: 8

});
