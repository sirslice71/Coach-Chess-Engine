//======================================
// evaluation.js
//======================================

import { Eval } from "./evalconstants.js";
import { trappedRookScore } from "./trappedrook.js";
import {

    PawnTable,

    PawnEndGameTable,

    KnightTable,

    KnightEndGameTable,

    BishopTable,

    BishopEndGameTable,

    RookTable,

    RookEndGameTable,

    QueenTable,

    QueenEndGameTable,

    KingMiddleGameTable,

    KingEndGameTable,

    mirror,
    taperSym,

    taper

} 
from "./pst.js";

import { Piece } from "../core/piece.js";
import Attack from "./attack.js";

const KNIGHT_MOBILITY_OFFSETS = [

    [-2, -1], [-2, 1],

    [-1, -2], [-1, 2],

    [1, -2], [1, 2],

    [2, -1], [2, 1]

];

const BISHOP_MOBILITY_DIRECTIONS = [

    [-1, -1], [-1, 1],

    [1, -1], [1, 1]

];

const ROOK_MOBILITY_DIRECTIONS = [

    [-1, 0], [1, 0],

    [0, -1], [0, 1]

];

const QUEEN_MOBILITY_DIRECTIONS = [

    [-1, -1], [-1, 1],

    [1, -1], [1, 1],

    [-1, 0], [1, 0],

    [0, -1], [0, 1]

];

const PAWN_STRUCTURE_CACHE_ENTRIES = 1 << 15;

// Stopper cap (stopperfix, 2026-12-10): a passed pawn's stopper-quality
// penalty may cancel the passer's own bonus (passed + promotion danger)
// times STOPPER_CAP_FRACTION, but never more - a well-stopped passer is
// worth about an ordinary pawn, not a liability. COACH_STOPPER_CAP=0
// restores the uncapped penalty.
const STOPPER_CAP_ON = !(
    typeof process !== "undefined" &&
    process.env &&
    process.env.COACH_STOPPER_CAP === "0"
);
// Codex review 2 (2026-12-14, P3): an explicit 0 is honoured (it used to
// become 1 via "|| 1"); negative/invalid values fall back to the default 1
// instead of turning the penalty into a bonus. Unset = 1 (unchanged).
const STOPPER_CAP_FRACTION_RAW =
    typeof process !== "undefined" && process.env &&
    process.env.COACH_STOPPER_CAP_FRACTION !== undefined &&
    process.env.COACH_STOPPER_CAP_FRACTION !== ""
        ? Number(process.env.COACH_STOPPER_CAP_FRACTION)
        : NaN;
const STOPPER_CAP_FRACTION =
    Number.isFinite(STOPPER_CAP_FRACTION_RAW) && STOPPER_CAP_FRACTION_RAW >= 0
        ? STOPPER_CAP_FRACTION_RAW
        : 1;

export default class Evaluation {

    static ENDGAME_SCALING =
        typeof process === "undefined" ||
        process.env?.COACH_ENDGAME_SCALING !== "0";

    static PAWN_STRUCTURE_CACHE =
        typeof process === "undefined" ||
        process.env?.COACH_PAWN_STRUCTURE_CACHE !== "0";

    constructor(board) {

        this.board = board;

        this.pawnStructureTable =
            new Array(PAWN_STRUCTURE_CACHE_ENTRIES);

        this.pawnStructureMask =
            PAWN_STRUCTURE_CACHE_ENTRIES - 1;

        this.pawnStructureProbes = 0;
        this.pawnStructureHits = 0;
        this.pawnStructureStores = 0;
        this.pawnStructureCollisions = 0;

    }

    //==================================
    // Main Evaluation
    //==================================

    //----------------------------------
    // C2: numeric-only evaluation. Same terms, same summation order
    // as evaluate().total, without building the breakdown object.
    // The search hot path uses this; evaluate() stays for the UI,
    // diagnostics and tests. Equivalence is pinned by a random-
    // position test (engine_regressions).
    //----------------------------------

    evaluateTotal() {

        const material = this.material();

        // Call order matches evaluate() (some terms share caches).
        const centerOccupation = this.evaluateCenterOccupation();
        const development = this.evaluateDevelopment();
        const coordination = this.evaluateOpeningPrinciples();
        const bishopFreedom = this.evaluateBishopFreedom();
        const queenDiscipline = this.evaluateQueenDiscipline();
        const castlingUrgency = this.evaluateCastlingUrgency().total;

        const opening =
            centerOccupation +
            development +
            bishopFreedom +
            queenDiscipline +
            castlingUrgency +
            0 +
            coordination;

        const pieceSquares = this.evaluatePieceSquares();
        const bishopPair = this.evaluateBishopPair();
        const activity = this.evaluateRookActivity();
        const openFiles = this.evaluateRookFileActivity();
        const rookConnection = this.evaluateKingRookCoordination();

        const outposts = this.evaluateOutposts();

        const position =
            pieceSquares +
            activity +
            0 +
            openFiles +
            bishopPair +
            rookConnection +
            outposts;

        const pawnShield = this.evaluatePawnShield();
        const kingSafety = this.evaluateKingSafety();
        const mopUp = this.evaluateLoneKingMopUp();

        const king =
            0 +
            pawnShield +
            kingSafety +
            mopUp;

        const pawns = this.evaluatePawnStructure().total;

        const mobility = this.evaluateMinorPieceMobility().total;

        const tactics =
            0 +
            0 +
            this.evaluateHangingPieces() +
            0 +
            this.evaluateThreats();

        return this.applyEndgameScale(
            material +
            opening +
            position +
            king +
            pawns +
            mobility +
            tactics
        );

    }

    //----------------------------------
    // Idea 19: endgame draw scaling. Multiplies the total by
    // scale/64 for material configurations that are much more
    // drawish than the raw numbers say. The scale is chosen by the
    // side the score favours, so the term is colour-symmetric, and
    // Math.trunc keeps it symmetric under sign flips.
    //   - strong side has no pawns and is less than a rook ahead in
    //     non-pawn material (KB v K, KR v KB, KRN v KR...): 8/64
    //   - only two knights v bare king: 0/64
    //   - bishop + rook pawn(s) on one rook file whose promotion
    //     square is the wrong colour for the bishop, and the
    //     defending king is on or next to that square: 0/64
    //   - opposite-coloured bishops, no other pieces: 32/64; with
    //     other pieces still on: 48/64
    //----------------------------------

    endgameScale(total) {

        if (total === 0) return 64;

        const strongWhite = total > 0;
        const board = this.board;
        const strong = strongWhite ? board.whitePieces : board.blackPieces;
        const weak = strongWhite ? board.blackPieces : board.whitePieces;

        const npm = side =>
            side.knights.length * 300 +
            side.bishops.length * 310 +
            side.rooks.length * 500 +
            side.queens.length * 900;

        const strongNpm = npm(strong);
        const weakNpm = npm(weak);

        if (strong.pawns.length === 0) {

            if (
                weakNpm === 0 &&
                weak.pawns.length === 0 &&
                strong.knights.length === 2 &&
                strongNpm === 600
            ) {
                return 0;
            }

            if (strongNpm - weakNpm < 400) {
                return 8;
            }

        }

        // wrong-coloured bishop + rook pawn(s)
        if (
            strong.pawns.length > 0 &&
            strong.bishops.length === 1 &&
            strong.knights.length === 0 &&
            strong.rooks.length === 0 &&
            strong.queens.length === 0 &&
            weakNpm === 0 &&
            // Defender pawns can let the rook pawn change file by a
            // capture (7k/6p1/6KP/5B2: hxg7+ Kg8 Be6#), so the
            // hard draw needs a bare defending king (Codex review
            // 2026-12-10).
            weak.pawns.length === 0
        ) {

            const file = strong.pawns[0] & 7;

            if (
                (file === 0 || file === 7) &&
                strong.pawns.every(sq => (sq & 7) === file)
            ) {

                const promo = strongWhite ? file : 56 + file;
                const bishopSq = strong.bishops[0];
                const colour = sq => ((sq >> 3) + (sq & 7)) & 1;
                const weakKing = strongWhite ? board.blackKing : board.whiteKing;

                if (
                    colour(bishopSq) !== colour(promo) &&
                    Math.max(
                        Math.abs((weakKing & 7) - (promo & 7)),
                        Math.abs((weakKing >> 3) - (promo >> 3))
                    ) <= 1
                ) {
                    return 0;
                }

            }

        }

        // opposite-coloured bishops
        if (
            strong.bishops.length === 1 &&
            weak.bishops.length === 1
        ) {

            const c1 = ((strong.bishops[0] >> 3) + (strong.bishops[0] & 7)) & 1;
            const c2 = ((weak.bishops[0] >> 3) + (weak.bishops[0] & 7)) & 1;

            if (c1 !== c2) {
                return (strongNpm === 310 && weakNpm === 310) ? 32 : 48;
            }

        }

        return 64;

    }

    applyEndgameScale(total) {

        if (!Evaluation.ENDGAME_SCALING) return total;

        const scale = this.endgameScale(total);

        return scale === 64 ? total : Math.trunc(total * scale / 64);

    }

    evaluate() {

        const score = {

            total: 0,

            material: {

                total: this.material()

            },

            opening: {

                centerOccupation: 0,

                development: 0,

                bishopFreedom: 0,

                queenDiscipline: 0,

                castlingLiveReadiness: 0,

                castlingCompleteHistory: 0,

                castlingAbortedHistory: 0,

                castlingHistoricalTotal: 0,

                castlingUrgency: 0,

                tempo: 0,

                coordination: 0,

                total: 0

            },

            position: {

                pieceSquares: 0,

                activity: 0,

                space: 0,

                openFiles: 0,

                bishopPair: 0,

                rookConnection: 0,

                outposts: 0,

                total: 0

            },

            king: {

                castled: 0,

                pawnShield: 0,

                safety: 0,

                total: 0

            },

            pawns: {

                passed: 0,

                promotionDanger: 0,

                stopperQuality: 0,

                isolated: 0,

                doubled: 0,

                backward: 0,

                connected: 0,

                total: 0

            },

            mobility: {

                legalMoves: 0,

                knights: 0,

                bishops: 0,

                rooks: 0,

                queens: 0,

                total: 0

            },

            tactics: {

                pins: 0,

                forks: 0,

                hanging: 0,

                discovered: 0,

                threats: 0,

                total: 0

            }

        };

        //----------------------------------
        // Material
        //----------------------------------

        score.material.total =
            this.material();

        //----------------------------------
        // Opening
        //----------------------------------

        score.opening.centerOccupation =
            this.evaluateCenterOccupation();

        score.opening.development =
            this.evaluateDevelopment();

        score.opening.coordination =
            this.evaluateOpeningPrinciples();

        score.opening.bishopFreedom =
            this.evaluateBishopFreedom();

        score.opening.queenDiscipline =
            this.evaluateQueenDiscipline();

        const castlingUrgency =
            this.evaluateCastlingUrgency();

        score.opening.castlingLiveReadiness =
            castlingUrgency.liveReadiness;

        score.opening.castlingCompleteHistory =
            castlingUrgency.castlingCompleteHistory;

        score.opening.castlingAbortedHistory =
            castlingUrgency.castlingAbortedHistory;

        score.opening.castlingHistoricalTotal =
            castlingUrgency.castlingHistoricalTotal;

        score.opening.castlingUrgency =
            castlingUrgency.total;

        // Tempo stays 0: Coach's static evaluation is strictly
        // White-relative (see the "stays White-relative regardless
        // of side to move" regression test), so a side-to-move
        // tempo bonus cannot live here -- it would make the same
        // position score differently with Black to move. A tempo
        // term belongs at the search level (added after the
        // White-relative -> side-to-move conversion), not in eval.

        score.opening.total =

            score.opening.centerOccupation +

            score.opening.development +

            score.opening.bishopFreedom +

            score.opening.queenDiscipline +

            score.opening.castlingUrgency +

            score.opening.tempo +

            score.opening.coordination;

        //----------------------------------
        // Position
        //----------------------------------

        score.position.pieceSquares =
            this.evaluatePieceSquares();

        score.position.bishopPair =
            this.evaluateBishopPair();

        score.position.activity =
            this.evaluateRookActivity();

        score.position.openFiles =
            this.evaluateRookFileActivity();

        score.position.rookConnection =
            this.evaluateKingRookCoordination();

        score.position.outposts =
            this.evaluateOutposts();

        score.position.total =

            score.position.pieceSquares +

            score.position.activity +

            score.position.space +

            score.position.openFiles +

            score.position.bishopPair +

            score.position.rookConnection +

            score.position.outposts;

        //----------------------------------
        // King
        //----------------------------------

        score.king.pawnShield =
            this.evaluatePawnShield();

        score.king.safety =
            this.evaluateKingSafety();

        score.king.mopUp =
            this.evaluateLoneKingMopUp();

        score.king.total =

            score.king.castled +

            score.king.pawnShield +

            score.king.safety +

            score.king.mopUp;

        //----------------------------------
        // Pawns
        //----------------------------------

        const pawnScore = this.evaluatePawnStructure();

        score.pawns = pawnScore;

        //----------------------------------
        // Mobility
        //----------------------------------

        const mobilityScore =
            this.evaluateMinorPieceMobility();

        score.mobility.knights =
            mobilityScore.knights;

        score.mobility.bishops =
            mobilityScore.bishops;

        score.mobility.rooks =
            mobilityScore.rooks;

        score.mobility.queens =
            mobilityScore.queens;

        score.mobility.total =
            mobilityScore.total;

        //----------------------------------
        // Tactics
        //----------------------------------

        score.tactics.hanging =
            this.evaluateHangingPieces();

        score.tactics.threats =
            this.evaluateThreats();

        score.tactics.total =

            score.tactics.pins +

            score.tactics.forks +

            score.tactics.hanging +

            score.tactics.discovered +

            score.tactics.threats;

        //----------------------------------
        // Final Score
        //----------------------------------

        const rawTotal =

            score.material.total +

            score.opening.total +

            score.position.total +

            score.king.total +

            score.pawns.total +

            score.mobility.total +

            score.tactics.total;

        // Idea 19: endgame draw scaling (scale/64; 64 = none).
        score.endgameScale =
            Evaluation.ENDGAME_SCALING ? this.endgameScale(rawTotal) : 64;

        score.total = this.applyEndgameScale(rawTotal);

        return score;

    }

    //----------------------------------
    // Evaluate Hanging Pieces
    //----------------------------------

    evaluateHangingPieces() {

        let score = 0;

        score += this.evaluateHangingPieceList(
            this.board.whitePieces.knights,
            true,
            Eval.HANGING_KNIGHT
        );

        score += this.evaluateHangingPieceList(
            this.board.whitePieces.bishops,
            true,
            Eval.HANGING_BISHOP
        );

        score += this.evaluateHangingPieceList(
            this.board.whitePieces.rooks,
            true,
            Eval.HANGING_ROOK
        );

        score += this.evaluateHangingPieceList(
            this.board.whitePieces.queens,
            true,
            Eval.HANGING_QUEEN
        );

        score += this.evaluateHangingPieceList(
            this.board.blackPieces.knights,
            false,
            Eval.HANGING_KNIGHT
        );

        score += this.evaluateHangingPieceList(
            this.board.blackPieces.bishops,
            false,
            Eval.HANGING_BISHOP
        );

        score += this.evaluateHangingPieceList(
            this.board.blackPieces.rooks,
            false,
            Eval.HANGING_ROOK
        );

        score += this.evaluateHangingPieceList(
            this.board.blackPieces.queens,
            false,
            Eval.HANGING_QUEEN
        );

        return score;

    }

    evaluateHangingPieceList(squares, white, penalty) {

        let score = 0;

        for (const square of squares) {

            const attacked =
                Attack.isSquareAttacked(
                    this.board,
                    square,
                    !white
                );

            if (!attacked) {
                continue;
            }

            const defended =
                Attack.isSquareAttacked(
                    this.board,
                    square,
                    white
                );

            if (!defended) {
                score += white ? penalty : -penalty;
            }

        }

        return score;

    }

    //----------------------------------
    // Evaluate Minor-Piece Mobility
    //----------------------------------

    evaluateMinorPieceMobility() {

        let whiteKnightMobility = 0;
        let blackKnightMobility = 0;
        let whiteBishopMobility = 0;
        let blackBishopMobility = 0;
        let whiteRookMobility = 0;
        let blackRookMobility = 0;
        let whiteQueenMobility = 0;
        let blackQueenMobility = 0;

        for (const square of this.board.whitePieces.knights) {

            whiteKnightMobility +=
                this.countKnightMobility(square, true);

        }

        for (const square of this.board.blackPieces.knights) {

            blackKnightMobility +=
                this.countKnightMobility(square, false);

        }

        for (const square of this.board.whitePieces.bishops) {

            whiteBishopMobility +=
                this.countBishopMobility(square, true);

        }

        for (const square of this.board.blackPieces.bishops) {

            blackBishopMobility +=
                this.countBishopMobility(square, false);

        }

        for (const square of this.board.whitePieces.rooks) {

            whiteRookMobility +=
                this.countSlidingMobility(
                    square, true, ROOK_MOBILITY_DIRECTIONS
                );

        }

        for (const square of this.board.blackPieces.rooks) {

            blackRookMobility +=
                this.countSlidingMobility(
                    square, false, ROOK_MOBILITY_DIRECTIONS
                );

        }

        for (const square of this.board.whitePieces.queens) {

            whiteQueenMobility +=
                this.countSlidingMobility(
                    square, true, QUEEN_MOBILITY_DIRECTIONS
                );

        }

        for (const square of this.board.blackPieces.queens) {

            blackQueenMobility +=
                this.countSlidingMobility(
                    square, false, QUEEN_MOBILITY_DIRECTIONS
                );

        }

        const knights =
            (whiteKnightMobility - blackKnightMobility) *
            Eval.KNIGHT_MOBILITY;

        const bishops =
            (whiteBishopMobility - blackBishopMobility) *
            Eval.BISHOP_MOBILITY;

        const rooks =
            (whiteRookMobility - blackRookMobility) *
            Eval.ROOK_MOBILITY;

        const queens =
            (whiteQueenMobility - blackQueenMobility) *
            Eval.QUEEN_MOBILITY;

        return {

            knights,

            bishops,

            rooks,

            queens,

            total: knights + bishops + rooks + queens

        };

    }

    //----------------------------------
    // Sliding-piece mobility (idea 7):
    // pseudo-legal destinations (empty or
    // enemy-occupied), excluding squares
    // attacked by an enemy pawn.
    //----------------------------------

    countSlidingMobility(square, white, directions) {

        const rank = square >> 3;
        const file = square & 7;

        let mobility = 0;

        for (const [rankStep, fileStep] of directions) {

            let targetRank = rank + rankStep;
            let targetFile = file + fileStep;

            while (
                targetRank >= 0 &&
                targetRank <= 7 &&
                targetFile >= 0 &&
                targetFile <= 7
            ) {

                const targetSquare =
                    targetRank * 8 + targetFile;

                const targetPiece =
                    this.board.pieceAt(targetSquare);

                if (targetPiece === Piece.EMPTY) {

                    if (
                        !Attack.pawn(
                            this.board, targetSquare, !white
                        )
                    ) {
                        mobility++;
                    }

                }

                else {

                    if (
                        white
                            ? targetPiece < 0
                            : targetPiece > 0
                    ) {

                        if (
                            !Attack.pawn(
                                this.board, targetSquare, !white
                            )
                        ) {
                            mobility++;
                        }

                    }

                    break;

                }

                targetRank += rankStep;
                targetFile += fileStep;

            }

        }

        return mobility;

    }

    countKnightMobility(square, white) {

        const rank = square >> 3;
        const file = square & 7;

        let mobility = 0;

        for (const [rankOffset, fileOffset] of KNIGHT_MOBILITY_OFFSETS) {

            const targetRank = rank + rankOffset;
            const targetFile = file + fileOffset;

            if (

                targetRank < 0 ||

                targetRank > 7 ||

                targetFile < 0 ||

                targetFile > 7

            ) {

                continue;

            }

            const targetPiece =
                this.board.pieceAt(

                    targetRank * 8 + targetFile

                );

            if (

                targetPiece === Piece.EMPTY ||

                (white ? targetPiece < 0 : targetPiece > 0)

            ) {

                mobility++;

            }

        }

        return mobility;

    }

    countBishopMobility(square, white) {

        const rank = square >> 3;
        const file = square & 7;

        let mobility = 0;

        for (const [rankStep, fileStep] of BISHOP_MOBILITY_DIRECTIONS) {

            let targetRank = rank + rankStep;
            let targetFile = file + fileStep;

            while (

                targetRank >= 0 &&

                targetRank <= 7 &&

                targetFile >= 0 &&

                targetFile <= 7

            ) {

                const targetPiece =
                    this.board.pieceAt(

                        targetRank * 8 + targetFile

                    );

                if (targetPiece === Piece.EMPTY) {

                    mobility++;

                }

                else {

                    if (

                        white

                            ? targetPiece < 0

                            : targetPiece > 0

                    ) {

                        mobility++;

                    }

                    break;

                }

                targetRank += rankStep;
                targetFile += fileStep;

            }

        }

        return mobility;

    }

    //----------------------------------
    // Evaluate Development
    //----------------------------------

    evaluateDevelopment() {

        let score = 0;

        let whiteMinorDeveloped = 0;
        let blackMinorDeveloped = 0;

        //----------------------------------
        // White Knights
        //----------------------------------

        if (this.board.pieceAt(57) !== Piece.WN) {

            score += Eval.DEVELOP_MINOR;
            whiteMinorDeveloped++;

        }

        if (this.board.pieceAt(62) !== Piece.WN) {

            score += Eval.DEVELOP_MINOR;
            whiteMinorDeveloped++;

        }

        //----------------------------------
        // White Bishops
        //----------------------------------

        if (this.board.pieceAt(58) !== Piece.WB) {

            score += Eval.DEVELOP_MINOR;
            whiteMinorDeveloped++;

        }

        if (this.board.pieceAt(61) !== Piece.WB) {

            score += Eval.DEVELOP_MINOR;
            whiteMinorDeveloped++;

        }

        //----------------------------------
        // Black Knights
        //----------------------------------

        if (this.board.pieceAt(1) !== Piece.BN) {

            score -= Eval.DEVELOP_MINOR;
            blackMinorDeveloped++;

        }

        if (this.board.pieceAt(6) !== Piece.BN) {

            score -= Eval.DEVELOP_MINOR;
            blackMinorDeveloped++;

        }

        //----------------------------------
        // Black Bishops
        //----------------------------------

        if (this.board.pieceAt(2) !== Piece.BB) {

            score -= Eval.DEVELOP_MINOR;
            blackMinorDeveloped++;

        }

        if (this.board.pieceAt(5) !== Piece.BB) {

            score -= Eval.DEVELOP_MINOR;
            blackMinorDeveloped++;

        }

        //----------------------------------
        // Fully Developed Bonus
        //----------------------------------

        if (whiteMinorDeveloped === 4) {

            score += Eval.DEVELOPMENT_COMPLETE;

        }

        if (blackMinorDeveloped === 4) {

            score -= Eval.DEVELOPMENT_COMPLETE;

        }

        //----------------------------------
        // Penalize early knight development
        // before any center-pawn move
        //----------------------------------

        const whiteCenterPawnsUntouched =
            this.board.pieceAt(51) === Piece.WP &&
            this.board.pieceAt(52) === Piece.WP;

        if (
            whiteCenterPawnsUntouched &&
            !this.isCastled(true)
        ) {

            if (this.board.pieceAt(57) !== Piece.WN) {
                score -= Eval.PREMATURE_KNIGHT;
            }

            if (this.board.pieceAt(62) !== Piece.WN) {
                score -= Eval.PREMATURE_KNIGHT;
            }

        }

        const blackCenterPawnsUntouched =
            this.board.pieceAt(11) === Piece.BP &&
            this.board.pieceAt(12) === Piece.BP;

        if (
            blackCenterPawnsUntouched &&
            !this.isCastled(false)
        ) {

            if (this.board.pieceAt(1) !== Piece.BN) {
                score += Eval.PREMATURE_KNIGHT;
            }

            if (this.board.pieceAt(6) !== Piece.BN) {
                score += Eval.PREMATURE_KNIGHT;
            }

        }

        //----------------------------------
        // Connected Rooks
        //----------------------------------

        if (this.hasConnectedRooks(true)) {

            score += Eval.CONNECTED_ROOKS;

        }

        if (this.hasConnectedRooks(false)) {

            score -= Eval.CONNECTED_ROOKS;

        }

        return score;

    }

    //==================================
    // Material
    //==================================

    //----------------------------------
    // Minor-piece imbalance (minorimb, 2026-12-10).
    // Plain material scores two minors (N 300 + B 310) almost level
    // with rook + pawn (600), so Coach happily gave B+N for R+P on
    // f7 against a castled king. Two minors are clearly better in the
    // middlegame and the gap shrinks toward the endgame. For every
    // net "two minors for one rook" a side has given, it loses
    // MINOR_IMB_MG (full middlegame) .. MINOR_IMB_EG (bare endgame),
    // tapered by game phase. Magnitude is rounded before the sign is
    // applied, so the term is exactly colour-symmetric.
    // COACH_MINOR_IMBALANCE=0 restores plain material exactly.
    //----------------------------------

    static MINOR_IMBALANCE =
        typeof process === "undefined" ||
        process.env?.COACH_MINOR_IMBALANCE !== "0";

    static MINOR_IMB_MG =
        (typeof process !== "undefined" &&
            process.env?.COACH_MINOR_IMB_MG !== undefined)
            ? Number(process.env.COACH_MINOR_IMB_MG)
            : 200;   // default

    static MINOR_IMB_EG =
        (typeof process !== "undefined" &&
            process.env?.COACH_MINOR_IMB_EG !== undefined)
            ? Number(process.env.COACH_MINOR_IMB_EG)
            : 20;   // default

    static MINOR_FOR_PAWNS =
        typeof process === "undefined" ||
        process.env?.COACH_MINOR_FOR_PAWNS !== "0";

    static MINOR_PAWNS_MG =
        (typeof process !== "undefined" &&
            process.env?.COACH_MINOR_PAWNS_MG !== undefined)
            ? Number(process.env.COACH_MINOR_PAWNS_MG)
            : 100;   // default

    static MINOR_PAWNS_EG =
        (typeof process !== "undefined" &&
            process.env?.COACH_MINOR_PAWNS_EG !== undefined)
            ? Number(process.env.COACH_MINOR_PAWNS_EG)
            : 20;   // default

    minorImbalance() {

        const w = this.board.whitePieces;
        const b = this.board.blackPieces;

        const dm =
            (w.knights.length + w.bishops.length) -
            (b.knights.length + b.bishops.length);
        const dr = w.rooks.length - b.rooks.length;

        let units = 0;

        if (Evaluation.MINOR_IMBALANCE) {
            if (dm <= -2 && dr >= 1) {
                units = -Math.min((-dm) >> 1, dr);      // White gave the minors
            } else if (dm >= 2 && dr <= -1) {
                units = Math.min(dm >> 1, -dr);         // Black gave the minors
            }
        }

        // Part 2 (COACH_MINOR_FOR_PAWNS=0 restores old): a side that is
        // down exactly one minor for one or two pawns, rooks and queens
        // level, queens still on.
        let pawnUnits = 0;

        if (
            Evaluation.MINOR_FOR_PAWNS &&
            (dm === 1 || dm === -1) &&
            dr === 0 &&
            w.queens.length === b.queens.length &&
            w.queens.length > 0
        ) {
            const dp = w.pawns.length - b.pawns.length;
            if (dm === -1 && dp >= 1 && dp <= 2) pawnUnits = -1;   // White gave the minor
            else if (dm === 1 && dp <= -1 && dp >= -2) pawnUnits = 1; // Black gave it
        }

        if (units === 0 && pawnUnits === 0) return 0;

        const phase = this.gamePhase();   // 24 = full middlegame, 0 = bare

        let score = 0;

        if (units !== 0) {
            score += units * Math.round(
                (Evaluation.MINOR_IMB_MG * phase +
                    Evaluation.MINOR_IMB_EG * (24 - phase)) / 24
            );
        }

        if (pawnUnits !== 0) {
            score += pawnUnits * Math.round(
                (Evaluation.MINOR_PAWNS_MG * phase +
                    Evaluation.MINOR_PAWNS_EG * (24 - phase)) / 24
            );
        }

        return score;

    }

    material() {

        const plain =
            this.board.whiteMaterial -
            this.board.blackMaterial;

        return (Evaluation.MINOR_IMBALANCE || Evaluation.MINOR_FOR_PAWNS)
            ? plain + this.minorImbalance()
            : plain;

    }

    evaluateRookFileActivity() {

        const whiteFiles = new Int8Array(8);
        const blackFiles = new Int8Array(8);

        for (const square of this.board.whitePieces.pawns) {
            whiteFiles[square & 7]++;
        }

        for (const square of this.board.blackPieces.pawns) {
            blackFiles[square & 7]++;
        }

        let score = 0;

        for (const square of this.board.whitePieces.rooks) {

            const file = square & 7;

            if (whiteFiles[file] !== 0) {
                continue;
            }

            score += blackFiles[file] === 0
                ? Eval.ROOK_OPEN_FILE
                : Eval.ROOK_HALF_OPEN_FILE;

        }

        for (const square of this.board.blackPieces.rooks) {

            const file = square & 7;

            if (blackFiles[file] !== 0) {
                continue;
            }

            score -= whiteFiles[file] === 0
                ? Eval.ROOK_OPEN_FILE
                : Eval.ROOK_HALF_OPEN_FILE;

        }

        // Trapped rooks (trappedrook step; COACH_TRAPPED_ROOK=0 = old).
        return score + trappedRookScore(this.board, this.gamePhase());

    }

    //----------------------------------
    // Bishop Pair (idea 7)
    //
    // Two bishops are worth more than the sum of
    // their parts; the bonus grows into the
    // endgame, where the pair covers both colours
    // unopposed. Tapered by game phase.
    //----------------------------------

    //----------------------------------
    // Idea 20: pawn attack maps (file-guarded; a8 = 0, White
    // pawns move toward lower indices).
    //----------------------------------

    pawnAttackMaps() {

        const w = this._pawnAttW || (this._pawnAttW = new Uint8Array(64));
        const b = this._pawnAttB || (this._pawnAttB = new Uint8Array(64));
        w.fill(0);
        b.fill(0);

        for (const sq of this.board.whitePieces.pawns) {
            const f = sq & 7;
            if (f > 0 && sq >= 9) w[sq - 9] = 1;
            if (f < 7 && sq >= 7) w[sq - 7] = 1;
        }

        for (const sq of this.board.blackPieces.pawns) {
            const f = sq & 7;
            if (f > 0 && sq + 7 < 64) b[sq + 7] = 1;
            if (f < 7 && sq + 9 < 64) b[sq + 9] = 1;
        }

        return { w, b };

    }

    // Idea 20: own pawn attacks an enemy N/B/R/Q.
    evaluateThreats() {

        const { w, b } = this.pawnAttackMaps();
        const W = this.board.whitePieces;
        const B = this.board.blackPieces;
        let score = 0;

        for (const sq of B.knights) if (w[sq]) score += Eval.THREAT_PAWN_ON_MINOR;
        for (const sq of B.bishops) if (w[sq]) score += Eval.THREAT_PAWN_ON_MINOR;
        for (const sq of B.rooks) if (w[sq]) score += Eval.THREAT_PAWN_ON_ROOK;
        for (const sq of B.queens) if (w[sq]) score += Eval.THREAT_PAWN_ON_QUEEN;

        for (const sq of W.knights) if (b[sq]) score -= Eval.THREAT_PAWN_ON_MINOR;
        for (const sq of W.bishops) if (b[sq]) score -= Eval.THREAT_PAWN_ON_MINOR;
        for (const sq of W.rooks) if (b[sq]) score -= Eval.THREAT_PAWN_ON_ROOK;
        for (const sq of W.queens) if (b[sq]) score -= Eval.THREAT_PAWN_ON_QUEEN;

        return score;

    }

    // Idea 20: knight/bishop outposts -- relative rank 4-6, defended
    // by an own pawn, and no enemy pawn on an adjacent file that
    // could ever advance to attack the square.
    //----------------------------------
    // Idea 20 Texel: feature counts for the tuner. Threat counts are
    // white-minus-black numbers of enemy pieces attacked by an own
    // pawn, split by piece type; outpost counts the same for
    // knight/bishop outposts. Read-only; search behaviour unchanged.
    //----------------------------------

    threatCounts() {

        const { w, b } = this.pawnAttackMaps();
        const W = this.board.whitePieces;
        const B = this.board.blackPieces;
        const c = { knights: 0, bishops: 0, rooks: 0, queens: 0 };

        for (const sq of B.knights) if (w[sq]) c.knights++;
        for (const sq of B.bishops) if (w[sq]) c.bishops++;
        for (const sq of B.rooks) if (w[sq]) c.rooks++;
        for (const sq of B.queens) if (w[sq]) c.queens++;
        for (const sq of W.knights) if (b[sq]) c.knights--;
        for (const sq of W.bishops) if (b[sq]) c.bishops--;
        for (const sq of W.rooks) if (b[sq]) c.rooks--;
        for (const sq of W.queens) if (b[sq]) c.queens--;

        return c;

    }

    outpostCounts() {

        const { w, b } = this.pawnAttackMaps();
        const W = this.board.whitePieces;
        const B = this.board.blackPieces;

        const safeFromBlack = sq => {
            const f = sq & 7, row = sq >> 3;
            for (const p of B.pawns) {
                const pf = p & 7;
                if ((pf === f - 1 || pf === f + 1) && (p >> 3) < row) return false;
            }
            return true;
        };

        const safeFromWhite = sq => {
            const f = sq & 7, row = sq >> 3;
            for (const p of W.pawns) {
                const pf = p & 7;
                if ((pf === f - 1 || pf === f + 1) && (p >> 3) > row) return false;
            }
            return true;
        };

        const c = { knights: 0, bishops: 0 };

        for (const sq of W.knights) {
            const row = sq >> 3;
            if (row >= 2 && row <= 4 && w[sq] && safeFromBlack(sq)) c.knights++;
        }
        for (const sq of W.bishops) {
            const row = sq >> 3;
            if (row >= 2 && row <= 4 && w[sq] && safeFromBlack(sq)) c.bishops++;
        }
        for (const sq of B.knights) {
            const row = sq >> 3;
            if (row >= 3 && row <= 5 && b[sq] && safeFromWhite(sq)) c.knights--;
        }
        for (const sq of B.bishops) {
            const row = sq >> 3;
            if (row >= 3 && row <= 5 && b[sq] && safeFromWhite(sq)) c.bishops--;
        }

        return c;

    }

    evaluateOutposts() {

        const { w, b } = this.pawnAttackMaps();
        const W = this.board.whitePieces;
        const B = this.board.blackPieces;

        const safeFromBlack = sq => {
            const f = sq & 7, row = sq >> 3;
            for (const p of B.pawns) {
                const pf = p & 7;
                if ((pf === f - 1 || pf === f + 1) && (p >> 3) < row) return false;
            }
            return true;
        };

        const safeFromWhite = sq => {
            const f = sq & 7, row = sq >> 3;
            for (const p of W.pawns) {
                const pf = p & 7;
                if ((pf === f - 1 || pf === f + 1) && (p >> 3) > row) return false;
            }
            return true;
        };

        let score = 0;

        // White: relative ranks 4-6 = rows 4..2; Black: rows 3..5.
        for (const sq of W.knights) {
            const row = sq >> 3;
            if (row >= 2 && row <= 4 && w[sq] && safeFromBlack(sq)) score += Eval.KNIGHT_OUTPOST;
        }
        for (const sq of W.bishops) {
            const row = sq >> 3;
            if (row >= 2 && row <= 4 && w[sq] && safeFromBlack(sq)) score += Eval.BISHOP_OUTPOST;
        }
        for (const sq of B.knights) {
            const row = sq >> 3;
            if (row >= 3 && row <= 5 && b[sq] && safeFromWhite(sq)) score -= Eval.KNIGHT_OUTPOST;
        }
        for (const sq of B.bishops) {
            const row = sq >> 3;
            if (row >= 3 && row <= 5 && b[sq] && safeFromWhite(sq)) score -= Eval.BISHOP_OUTPOST;
        }

        return score;

    }

    evaluateBishopPair() {

        const phase = this.gamePhase();

        const pairBonus = taper(
            Eval.BISHOP_PAIR_MG,
            Eval.BISHOP_PAIR_EG,
            phase
        );

        let score = 0;

        if (this.board.whitePieces.bishops.length >= 2) {
            score += pairBonus;
        }

        if (this.board.blackPieces.bishops.length >= 2) {
            score -= pairBonus;
        }

        return score;

    }

    //----------------------------------
    // Rook Activity (idea 7)
    //
    // Rook on the 7th rank (2nd for Black) and
    // rook behind a friendly passed pawn. This is
    // separate from evaluateRookFileActivity(),
    // which only scores open / half-open files.
    //----------------------------------

    evaluateRookActivity() {

        let score = 0;

        const whitePassers =
            this.computePassedPawnSquares(
                this.board.whitePieces.pawns,
                this.board.blackPieces.pawns,
                true
            );

        const blackPassers =
            this.computePassedPawnSquares(
                this.board.blackPieces.pawns,
                this.board.whitePieces.pawns,
                false
            );

        // Count rooks behind a friendly passer per side first: the
        // endgame extra below is one rounding over the net count
        // (like the king-safety taper), so the linear Texel model
        // reproduces it to 0.5 cp.
        let whiteBehind = 0;
        let blackBehind = 0;

        for (const square of this.board.whitePieces.rooks) {

            const rank = square >> 3;
            const file = square & 7;

            if (rank === 1) {
                score += Eval.ROOK_ON_SEVENTH;
            }

            for (const passer of whitePassers) {

                if (
                    (passer & 7) === file &&
                    (passer >> 3) < rank
                ) {
                    score += Eval.ROOK_BEHIND_PASSER;
                    whiteBehind++;
                    break;
                }

            }

        }

        for (const square of this.board.blackPieces.rooks) {

            const rank = square >> 3;
            const file = square & 7;

            if (rank === 6) {
                score -= Eval.ROOK_ON_SEVENTH;
            }

            for (const passer of blackPassers) {

                if (
                    (passer & 7) === file &&
                    (passer >> 3) > rank
                ) {
                    score -= Eval.ROOK_BEHIND_PASSER;
                    blackBehind++;
                    break;
                }

            }

        }

        //----------------------------------
        // Rook behind passer, endgame extra (EVAL_GAPS candidate #4)
        //
        // The base ROOK_BEHIND_PASSER (idea 7, Texel-tuned to 7) is
        // a single constant, but a rook behind a passer is worth
        // much more in the endgame than in the middlegame. This
        // extra is scaled by the endgame weight only, so at the
        // hand-set start values the endgame total is 14 against
        // the middlegame 7. One rounding over the net count.
        //----------------------------------

        if (whiteBehind !== blackBehind) {

            const phase = this.gamePhase();

            // taperSym (rounding half away from zero), not
            // Math.round: a position and its colour flip must
            // score exactly opposite -- Math.round(-3.5) is -3
            // while Math.round(3.5) is 4.
            score += taperSym(
                0,
                Eval.ROOK_BEHIND_PASSER_EG_EXTRA *
                    (whiteBehind - blackBehind),
                phase
            );

        }

        return score;

    }

    evaluateKingRookCoordination() {

        const phase = this.gamePhase();

        if (phase < 8) {
            return 0;
        }

        const whiteCoordination =
            this.evaluateKingRookCoordinationForSide(true);

        const blackCoordination =
            this.evaluateKingRookCoordinationForSide(false);

        return Math.round(
            (whiteCoordination - blackCoordination) *
            phase / 24
        );

    }

    evaluateKingRookCoordinationForSide(white) {

        if (this.isCastled(white)) {
            return 0;
        }

        const enemyHeavyPieces = white
            ? this.board.blackPieces.queens.length +
                this.board.blackPieces.rooks.length
            : this.board.whitePieces.queens.length +
                this.board.whitePieces.rooks.length;

        if (enemyHeavyPieces === 0) {
            return 0;
        }

        const kingSquare = white
            ? this.board.whiteKing
            : this.board.blackKing;

        const kingSideBlock =
            white
                ? kingSquare === 61 &&
                    this.board.pieceAt(63) === Piece.WR
                : kingSquare === 5 &&
                    this.board.pieceAt(7) === Piece.BR;

        const queenSideBlock =
            white
                ? kingSquare === 59 &&
                    this.board.pieceAt(56) === Piece.WR
                : kingSquare === 3 &&
                    this.board.pieceAt(0) === Piece.BR;

        if (!kingSideBlock && !queenSideBlock) {
            return 0;
        }

        return Eval.KING_BLOCKS_ROOK;

    }

    // Texel step: the whole PST (kings included) is the board's running
    // MG/EG sums blended once by phase. See pst.js.
    evaluatePieceSquares() {

        return taperSym(
            this.board.psqMG,
            this.board.psqEG,
            this.gamePhase()
        );

    }

    // Pre-Texel per-piece tapered loop (each piece rounded separately).
    // Not used by the evaluation; kept as a reference for diagnostics.
    evaluatePieceSquaresPerPiece() {

        let score = 0;

        // Game phase: 24 = opening, 0 = bare-king endgame. Every
        // piece-square table is now a tapered MG/EG pair blended by
        // this phase (the king already was).

        const phase = this.gamePhase();

        //----------------------------------
        // White Pawns
        //----------------------------------

        for (const square of this.board.whitePieces.pawns) {

            score += taper(
                PawnTable[square],
                PawnEndGameTable[square],
                phase
            );

        }

        //----------------------------------
        // Black Pawns
        //----------------------------------

        for (const square of this.board.blackPieces.pawns) {

            score -= taper(
                PawnTable[mirror(square)],
                PawnEndGameTable[mirror(square)],
                phase
            );

        }

        //----------------------------------
        // White Knights
        //----------------------------------

        for (const square of this.board.whitePieces.knights) {

            score += taper(
                KnightTable[mirror(square)],
                KnightEndGameTable[mirror(square)],
                phase
            );

        }

        //----------------------------------
        // Black Knights
        //----------------------------------

        for (const square of this.board.blackPieces.knights) {

            score -= taper(
                KnightTable[square],
                KnightEndGameTable[square],
                phase
            );

        }

        //----------------------------------
        // White Bishops
        //----------------------------------

        for (const square of this.board.whitePieces.bishops) {

            score += taper(
                BishopTable[mirror(square)],
                BishopEndGameTable[mirror(square)],
                phase
            );

        }

        //----------------------------------
        // Black Bishops
        //----------------------------------

        for (const square of this.board.blackPieces.bishops) {

            score -= taper(
                BishopTable[square],
                BishopEndGameTable[square],
                phase
            );

        }

        //----------------------------------
        // White Rooks
        //----------------------------------

        for (const square of this.board.whitePieces.rooks) {

            score += taper(
                RookTable[mirror(square)],
                RookEndGameTable[mirror(square)],
                phase
            );

        }

        //----------------------------------
        // Black Rooks
        //----------------------------------

        for (const square of this.board.blackPieces.rooks) {

            score -= taper(
                RookTable[square],
                RookEndGameTable[square],
                phase
            );

        }

        //----------------------------------
        // White Queens
        //----------------------------------

        for (const square of this.board.whitePieces.queens) {

            score += taper(
                QueenTable[mirror(square)],
                QueenEndGameTable[mirror(square)],
                phase
            );

        }

        //----------------------------------
        // Black Queens
        //----------------------------------

        for (const square of this.board.blackPieces.queens) {

            score -= taper(
                QueenTable[square],
                QueenEndGameTable[square],
                phase
            );

        }

        //----------------------------------
        // King Tables
        //----------------------------------

        const whiteMG =
            KingMiddleGameTable[
                mirror(this.board.whiteKing)
            ];

        const blackMG =
            KingMiddleGameTable[
                this.board.blackKing
            ];

        const whiteEG =
            KingEndGameTable[
                mirror(this.board.whiteKing)
            ];

        const blackEG =
            KingEndGameTable[
                this.board.blackKing
            ];

        score += taper(whiteMG, whiteEG, phase);

        score -= taper(blackMG, blackEG, phase);

        return score;

    }

    // Lab breakdown of the piece-square term. Rows are summed
    // UNROUNDED per category (MG and EG separately) and the total is
    // the once-rounded aggregate the evaluation actually uses
    // (evaluatePieceSquares). Rows are rounded and then reconciled
    // (largest remainder) so they add up to that total exactly
    // (Codex review 2026-12-10: rows/total used the pre-Texel
    // per-piece rounding and could disagree with the real term).
    debugPieceSquares(logPawns = false) {

        const phase = this.gamePhase();
        const board = this.board;

        const mg = { pawn: 0, knight: 0, bishop: 0, rook: 0, queen: 0, king: 0 };
        const eg = { pawn: 0, knight: 0, bishop: 0, rook: 0, queen: 0, king: 0 };

        const add = (row, mgTable, egTable, index, sign) => {
            mg[row] += sign * mgTable[index];
            eg[row] += sign * egTable[index];
        };

        for (const square of board.whitePieces.pawns) {
            if (logPawns) {
                console.log(
                    `White Pawn ${square} -> PST[${square}] = ${taper(PawnTable[square], PawnEndGameTable[square], phase)}`
                );
            }
            add("pawn", PawnTable, PawnEndGameTable, square, 1);
        }

        for (const square of board.blackPieces.pawns) {
            const index = mirror(square);
            if (logPawns) {
                console.log(
                    `Black Pawn ${square} -> PST[${index}] = ${taper(PawnTable[index], PawnEndGameTable[index], phase)}`
                );
            }
            add("pawn", PawnTable, PawnEndGameTable, index, -1);
        }

        const pieces = [
            ["knight", "knights", KnightTable, KnightEndGameTable],
            ["bishop", "bishops", BishopTable, BishopEndGameTable],
            ["rook", "rooks", RookTable, RookEndGameTable],
            ["queen", "queens", QueenTable, QueenEndGameTable]
        ];

        for (const [row, list, mgTable, egTable] of pieces) {
            for (const square of board.whitePieces[list]) {
                add(row, mgTable, egTable, mirror(square), 1);
            }
            for (const square of board.blackPieces[list]) {
                add(row, mgTable, egTable, square, -1);
            }
        }

        add("king", KingMiddleGameTable, KingEndGameTable, mirror(board.whiteKing), 1);
        add("king", KingMiddleGameTable, KingEndGameTable, board.blackKing, -1);

        const rows = Object.keys(mg);
        const exact = {};
        const score = {};

        for (const row of rows) {
            exact[row] = (mg[row] * phase + eg[row] * (24 - phase)) / 24;
            score[row] = taperSym(mg[row], eg[row], phase);
        }

        const total = this.evaluatePieceSquares();
        let diff = total - rows.reduce((sum, row) => sum + score[row], 0);

        while (diff !== 0) {
            const step = diff > 0 ? 1 : -1;
            let pick = rows[0];
            let bestGap = -Infinity;
            for (const row of rows) {
                const gap = step * (exact[row] - score[row]);
                if (gap > bestGap) {
                    bestGap = gap;
                    pick = row;
                }
            }
            score[pick] += step;
            diff -= step;
        }

        score.total = total;

        return score;

    }

    //----------------------------------
    // Evaluate Pawn Structure
    //----------------------------------

    evaluatePawnStructure() {

        const score = {

            passed: 0,

            promotionDanger: 0,

            stopperQuality: 0,

            advance: 0,

            distantKing: 0,

            isolated: 0,

            doubled: 0,

            backward: 0,

            connected: 0,

            total: 0

        };

        const structure = this.pawnStructureFacts();
        const phase = this.gamePhase();

        score.isolated = structure.isolated;
        score.doubled = structure.doubled;
        score.connected = structure.connected;

        const whitePassedSquares = structure.whitePassedSquares;
        const blackPassedSquares = structure.blackPassedSquares;

        //----------------------------------
        // White Pawns
        //----------------------------------

        for (const square of this.board.whitePieces.pawns) {

            //----------------------------------
            // Passed Pawn
            //----------------------------------

            if (whitePassedSquares.has(square)) {

                score.passed += this.evaluatePassedPawnBonus(
                    square,
                    true,
                    phase,
                    whitePassedSquares
                );

                score.promotionDanger +=
                    this.evaluatePromotionDanger(
                        square,
                        true,
                        phase
                    );

                score.stopperQuality +=
                    this.evaluateStopperQuality(
                        square,
                        true
                    );

            }

        }

        //----------------------------------
        // Black Pawns
        //----------------------------------

        for (const square of this.board.blackPieces.pawns) {

            //----------------------------------
            // Passed Pawn
            //----------------------------------

            if (blackPassedSquares.has(square)) {

                score.passed -= this.evaluatePassedPawnBonus(
                    square,
                    false,
                    phase,
                    blackPassedSquares
                );

                score.promotionDanger -=
                    this.evaluatePromotionDanger(
                        square,
                        false,
                        phase
                    );

                score.stopperQuality +=
                    this.evaluateStopperQuality(
                        square,
                        false
                    );

            }

        }

        //----------------------------------
        // Endgame passer advancement + distant
        // defending king (EVAL_GAPS candidate
        // #4). Aggregate terms over all passers
        // (one taperSym each), so the linear
        // Texel model reproduces them exactly
        // -- see evaluatePassedPawnAdvance /
        // evaluatePassedPawnDistantKing below.
        //----------------------------------

        score.advance = this.evaluatePassedPawnAdvance(
            whitePassedSquares,
            blackPassedSquares,
            phase
        );

        score.distantKing = this.evaluatePassedPawnDistantKing(
            whitePassedSquares,
            blackPassedSquares,
            phase
        );

        score.total =

            score.passed +

            score.promotionDanger +

            score.stopperQuality +

            score.advance +

            score.distantKing +

            score.connected +

            score.isolated +

            score.doubled +

            score.backward;

        return score;

    }

    pawnStructureFacts() {

        if (!Evaluation.PAWN_STRUCTURE_CACHE) {
            return this.buildPawnStructureFacts();
        }

        this.pawnStructureKeyInto();
        const keyLo = this.pawnKeyLo;
        const keyHi = this.pawnKeyHi;
        const index = keyLo & this.pawnStructureMask;
        const entry = this.pawnStructureTable[index];

        this.pawnStructureProbes++;

        if (entry && entry.keyLo === keyLo && entry.keyHi === keyHi) {
            this.pawnStructureHits++;
            return entry.facts;
        }

        if (entry) {
            this.pawnStructureCollisions++;
        }

        const facts = this.buildPawnStructureFacts();

        this.pawnStructureTable[index] = { keyLo, keyHi, facts };
        this.pawnStructureStores++;

        return facts;

    }

    // int32-pair pawn key (same XOR of the same Zobrist keys as
    // pawnStructureKey(), split into halves).
    pawnStructureKeyInto() {

        let lo = 0, hi = 0;
        const z = this.board.zobrist;
        const PL = z.pieceLo, PH = z.pieceHi;

        for (const square of this.board.whitePieces.pawns) {
            lo ^= PL[square]; hi ^= PH[square];
        }

        for (const square of this.board.blackPieces.pawns) {
            lo ^= PL[384 + square]; hi ^= PH[384 + square];
        }

        this.pawnKeyLo = lo;
        this.pawnKeyHi = hi;

    }

    pawnStructureKey() {

        let key = 0n;
        const pieceKeys = this.board.zobrist.pieces;

        for (const square of this.board.whitePieces.pawns) {
            key ^= pieceKeys[0][square];
        }

        for (const square of this.board.blackPieces.pawns) {
            key ^= pieceKeys[6][square];
        }

        return key;

    }

    buildPawnStructureFacts() {

        const whitePawns = this.board.whitePieces.pawns;
        const blackPawns = this.board.blackPieces.pawns;
        const whiteFiles = new Uint8Array(8);
        const blackFiles = new Uint8Array(8);

        for (const square of whitePawns) {
            whiteFiles[square & 7]++;
        }

        for (const square of blackPawns) {
            blackFiles[square & 7]++;
        }

        const whitePassedSquares =
            this.computePassedPawnSquares(whitePawns, blackPawns, true);
        const blackPassedSquares =
            this.computePassedPawnSquares(blackPawns, whitePawns, false);

        let isolated = 0;
        let doubled = 0;
        let connected = 0;

        for (const square of whitePawns) {
            const file = square & 7;
            const rank = square >> 3;

            if (whiteFiles[file] > 1) {
                doubled += Eval.DOUBLED_PAWN;
            }

            if (
                (file === 0 || whiteFiles[file - 1] === 0) &&
                (file === 7 || whiteFiles[file + 1] === 0)
            ) {
                isolated += Eval.ISOLATED_PAWN;
            }

            if (whitePawns.some(pawn =>
                Math.abs((pawn & 7) - file) === 1 &&
                Math.abs((pawn >> 3) - rank) <= 1
            )) {
                connected += Eval.CONNECTED_PAWN;
            }
        }

        for (const square of blackPawns) {
            const file = square & 7;
            const rank = square >> 3;

            if (blackFiles[file] > 1) {
                doubled -= Eval.DOUBLED_PAWN;
            }

            if (
                (file === 0 || blackFiles[file - 1] === 0) &&
                (file === 7 || blackFiles[file + 1] === 0)
            ) {
                isolated -= Eval.ISOLATED_PAWN;
            }

            if (blackPawns.some(pawn =>
                Math.abs((pawn & 7) - file) === 1 &&
                Math.abs((pawn >> 3) - rank) <= 1
            )) {
                connected -= Eval.CONNECTED_PAWN;
            }
        }

        return {
            whitePassedSquares,
            blackPassedSquares,
            isolated,
            doubled,
            connected
        };

    }

    //----------------------------------
    // Passed Pawn Detection
    //
    // A pawn is passed when no enemy pawn on its own
    // file or an adjacent file stands between it and
    // its promotion square. Extracted as its own helper
    // (same logic evaluatePawnStructure() already used
    // inline) so it can be computed once per side up
    // front -- the bonus calculation below needs each
    // side's full set of passed pawns anyway, for the
    // connected-passed bonus.
    //----------------------------------

    computePassedPawnSquares(ownPawns, enemyPawns, white) {

        const passedSquares = new Set();

        for (const square of ownPawns) {

            const file = square & 7;

            let passed = true;

            for (const enemy of enemyPawns) {

                const enemyFile = enemy & 7;

                if (Math.abs(enemyFile - file) > 1) {
                    continue;
                }

                const blocksWhite = white && enemy < square;
                const blocksBlack = !white && enemy > square;

                if (blocksWhite || blocksBlack) {
                    passed = false;
                    break;
                }

            }

            if (passed) {
                passedSquares.add(square);
            }

        }

        return passedSquares;

    }

    //----------------------------------
    // Chebyshev (king-move) distance between two
    // squares. Used only by the passed-pawn king-
    // support term below.
    //----------------------------------

    squareDistance(a, b) {

        const rankA = a >> 3;
        const fileA = a & 7;

        const rankB = b >> 3;
        const fileB = b & 7;

        return Math.max(
            Math.abs(rankA - rankB),
            Math.abs(fileA - fileB)
        );

    }

    //----------------------------------
    // Passed Pawn Bonus (v1 endgame conversion helper)
    //
    // base:      rank + phase tapered bonus, using the
    //            same MG/EG blend already used for the
    //            King piece-square tables.
    // connected: extra bonus if an adjacent-file passed
    //            pawn stands within one rank.
    // protected: extra bonus if the pawn is currently
    //            defended by any friendly unit.
    // king:      extra bonus in the endgame when the
    //            advancing side's own king is close to
    //            the pawn or the square directly in
    //            front of it (only checked once the
    //            pawn is already fairly advanced).
    // blocked:   penalty if an enemy piece sits directly
    //            in front of the pawn, larger if that
    //            piece is the enemy king.
    //
    // Values are intentionally modest -- see
    // evalconstants.js. This is v1, not a full
    // endgame engine.
    //----------------------------------

    evaluatePassedPawnBonus(square, white, phase, ownPassedSquares) {

        const rankIndex = square >> 3;

        // Own-perspective advancement: 2 = starting
        // rank, 7 = one step from promotion.
        const advancement = white
            ? 8 - rankIndex
            : rankIndex + 1;

        const mgBonus =
            Eval.PASSED_PAWN_BY_RANK_MG[advancement] || 0;

        const egBonus =
            Eval.PASSED_PAWN_BY_RANK_EG[advancement] || 0;

        let bonus = Math.round(
            (mgBonus * phase + egBonus * (24 - phase)) / 24
        );

        const file = square & 7;
        const rank = square >> 3;

        const frontSquare = white
            ? square - 8
            : square + 8;

        //----------------------------------
        // Connected passed pawn
        //----------------------------------

        let hasConnectedPasser = false;

        for (const otherSquare of ownPassedSquares) {

            if (otherSquare === square) {
                continue;
            }

            const otherFile = otherSquare & 7;
            const otherRank = otherSquare >> 3;

            if (
                Math.abs(otherFile - file) === 1 &&
                Math.abs(otherRank - rank) <= 1
            ) {

                bonus += Eval.CONNECTED_PASSED_PAWN;
                hasConnectedPasser = true;
                break;

            }

        }

        //----------------------------------
        // Protected passed pawn
        //----------------------------------

        if (Attack.isSquareAttacked(this.board, square, white)) {
            bonus += Eval.PROTECTED_PASSED_PAWN;
        }

        //----------------------------------
        // King support (endgame only, and only
        // once the pawn is already fairly advanced)
        //----------------------------------

        let kingSupported = false;

        if (advancement >= 5) {

            const kingSquare = white
                ? this.board.whiteKing
                : this.board.blackKing;

            const distanceToPawn =
                this.squareDistance(kingSquare, square);

            const distanceToFront =
                (frontSquare >= 0 && frontSquare <= 63)
                    ? this.squareDistance(kingSquare, frontSquare)
                    : distanceToPawn;

            const bestDistance =
                Math.min(distanceToPawn, distanceToFront);

            if (bestDistance <= 2) {

                kingSupported = true;

                const endgameWeight = (24 - phase) / 24;

                bonus += Math.round(
                    Eval.KING_SUPPORTS_PASSED_PAWN *
                    endgameWeight
                );

            }

        }

        //----------------------------------
        // Blocker penalty
        //----------------------------------

        if (frontSquare >= 0 && frontSquare <= 63) {

            const frontPiece =
                this.board.pieceAt(frontSquare);

            if (frontPiece !== Piece.EMPTY) {

                const isEnemyPiece = white
                    ? frontPiece < 0
                    : frontPiece > 0;

                if (isEnemyPiece) {

                    const enemyKingSquare = white
                        ? this.board.blackKing
                        : this.board.whiteKing;

                    bonus += (frontSquare === enemyKingSquare)
                        ? Eval.PASSED_PAWN_BLOCKED_BY_KING
                        : Eval.PASSED_PAWN_BLOCKED;

                }

            }

        }

        //----------------------------------
        // Lone runner damping (rook-ending guard)
        //
        // A far-advanced passer with no king escort, no
        // connected passer and no pawn defence, while the enemy
        // still has a rook in a low-piece ending, is often
        // caught before promoting. Shave a little off the raw
        // advancement bonus, scaled by how far it has run and by
        // how deep into the endgame we are. See evalconstants.js.
        //----------------------------------

        if (
            advancement >= Eval.LONE_RUNNER_MIN_ADVANCEMENT &&
            phase <= Eval.LONE_RUNNER_PHASE_MAX &&
            !kingSupported &&
            !hasConnectedPasser &&
            this.enemyHasRook(white) &&
            !this.isDefendedByOwnPawn(square, white)
        ) {

            const endgameWeight = (24 - phase) / 24;

            bonus += Math.round(
                Eval.LONE_RUNNER_ENDGAME *
                (advancement - 5) *
                endgameWeight
            );

        }

        return Math.max(0, bonus);

    }

    //----------------------------------
    // Passed Pawn Advancement, Endgame (EVAL_GAPS candidate #4)
    //
    // The v1 by-rank table grows with advancement, but the blunder
    // analysis shows advanced passers are still undervalued in
    // endgames (13/100 endgame blunders: Stockfish rates the mover
    // >=150 cp better than Coach while Coach's passed-pawn term is
    // >=30 cp). This term adds a per-rank-of-advancement bonus on
    // top of the table, so a 7th-rank passer earns 5x the per-rank
    // value and a 2nd-rank passer earns nothing. MG starts at 0:
    // middlegame advancement is already priced by the table, and
    // the finding is endgame-specific -- the Texel tune decides
    // whether MG should stay 0.
    //
    // Distant defending king: a king that has to walk across the
    // board cannot stop the pawn. Per square of Chebyshev distance
    // from the defending king to the promotion square beyond
    // PASSED_PAWN_DISTANT_KING_FREE. A king already on top of the
    // promotion square earns nothing (the near-king discount
    // already lives in promotionDanger).
    //
    // Both terms are white-minus-black aggregates with one
    // taperSym each (like king safety / king flight), so the
    // linear Texel model reproduces them to 0.5 cp and a colour
    // flip negates them exactly. The read-only *Values() helpers
    // expose the raw per-side features for the tuner.
    //----------------------------------

    passedPawnAdvanceValues(whitePassedSquares, blackPassedSquares) {

        let white = 0;
        let black = 0;

        for (const square of whitePassedSquares) {

            const advancement = 8 - (square >> 3);

            white += Math.max(0, advancement - 2);

        }

        for (const square of blackPassedSquares) {

            const advancement = (square >> 3) + 1;

            black += Math.max(0, advancement - 2);

        }

        return { white, black };

    }

    evaluatePassedPawnAdvance(whitePassedSquares, blackPassedSquares, phase) {

        const values =
            this.passedPawnAdvanceValues(
                whitePassedSquares,
                blackPassedSquares
            );

        const diff = values.white - values.black;

        return taperSym(
            Eval.PASSED_PAWN_ADVANCE_MG * diff,
            Eval.PASSED_PAWN_ADVANCE_EG * diff,
            phase
        );

    }

    passedPawnDistantKingValues(whitePassedSquares, blackPassedSquares) {

        let white = 0;
        let black = 0;

        const whiteKingSquare = this.board.whiteKing;
        const blackKingSquare = this.board.blackKing;
        const free = Eval.PASSED_PAWN_DISTANT_KING_FREE;

        for (const square of whitePassedSquares) {

            const promotionSquare = square & 7;

            const distance =
                this.squareDistance(blackKingSquare, promotionSquare);

            white += Math.max(0, distance - free);

        }

        for (const square of blackPassedSquares) {

            const promotionSquare = 56 + (square & 7);

            const distance =
                this.squareDistance(whiteKingSquare, promotionSquare);

            black += Math.max(0, distance - free);

        }

        return { white, black };

    }

    evaluatePassedPawnDistantKing(whitePassedSquares, blackPassedSquares, phase) {

        const values =
            this.passedPawnDistantKingValues(
                whitePassedSquares,
                blackPassedSquares
            );

        const diff = values.white - values.black;

        return taperSym(
            Eval.PASSED_PAWN_DISTANT_KING_MG * diff,
            Eval.PASSED_PAWN_DISTANT_KING_EG * diff,
            phase
        );

    }

    //----------------------------------
    // Promotion Danger (v1)
    //
    // Separate from the raw passed-pawn bonus above:
    // this term tries to answer a different question.
    //
    // Passed bonus:
    // "How valuable is this pawn in general?"
    //
    // Promotion danger:
    // "How close is this pawn to creating an immediate
    //  promotion problem for the defender?"
    //
    // Activated only for advanced passers (5th/6th/7th
    // own-perspective ranks). The idea is to notice when
    // the route to promotion is short, the next squares are
    // supported, and the defending side does not securely
    // control the critical squares.
    //
    // This stays cheap:
    // - only runs for already-detected passed pawns
    // - scans at most a few squares to promotion
    // - reuses Attack.isSquareAttacked() for only the
    //   critical front / promotion squares
    //----------------------------------

    evaluatePromotionDanger(square, white, phase) {

        const rankIndex = square >> 3;

        const advancement = white
            ? 8 - rankIndex
            : rankIndex + 1;

        if (advancement < 5) {
            return 0;
        }

        const mgBonus =
            Eval.PROMOTION_DANGER_BY_RANK_MG[
                advancement
            ] || 0;

        const egBonus =
            Eval.PROMOTION_DANGER_BY_RANK_EG[
                advancement
            ] || 0;

        let bonus = Math.round(
            (
                mgBonus * phase +
                egBonus * (24 - phase)
            ) / 24
        );

        const step = white ? -8 : 8;

        const frontSquare = square + step;

        const promotionSquare = white
            ? (square & 7)
            : 56 + (square & 7);

        //----------------------------------
        // Clear path squares
        //
        // Reward every empty square between the pawn and the
        // first blocker/promotion. The route matters because
        // a short, open runway is exactly what turns a passed
        // pawn into an urgent tactical problem.
        //----------------------------------

        for (
            let target = frontSquare;
            target >= 0 && target <= 63;
            target += step
        ) {

            if (this.board.pieceAt(target) !== Piece.EMPTY) {
                break;
            }

            bonus += Eval.PROMOTION_PATH_CLEAR;

            if (target === promotionSquare) {
                break;
            }

        }

        //----------------------------------
        // Next-step square control
        //----------------------------------

        if (frontSquare >= 0 && frontSquare <= 63) {

            const ownFrontControl =
                Attack.isSquareAttacked(
                    this.board,
                    frontSquare,
                    white
                );

            const enemyFrontControl =
                Attack.isSquareAttacked(
                    this.board,
                    frontSquare,
                    !white
                );

            if (ownFrontControl) {
                bonus += Eval.PROMOTION_FRONT_CONTROL;
            }

            if (enemyFrontControl && !ownFrontControl) {
                bonus += Eval.PROMOTION_FRONT_CONTESTED;
            }

        }

        //----------------------------------
        // Promotion-square control
        //----------------------------------

        const ownPromotionControl =
            Attack.isSquareAttacked(
                this.board,
                promotionSquare,
                white
            );

        const enemyPromotionControl =
            Attack.isSquareAttacked(
                this.board,
                promotionSquare,
                !white
            );

        if (ownPromotionControl) {
            bonus += Eval.PROMOTION_SQUARE_CONTROL;
        }

        if (enemyPromotionControl && !ownPromotionControl) {
            bonus += Eval.PROMOTION_SQUARE_CONTESTED;
        }

        //----------------------------------
        // Defending king proximity
        //
        // If the enemy king is already on top of the key
        // stopping squares, discount the urgency somewhat.
        //----------------------------------

        const enemyKingSquare = white
            ? this.board.blackKing
            : this.board.whiteKing;

        const distanceToFront =
            (frontSquare >= 0 && frontSquare <= 63)
                ? this.squareDistance(
                    enemyKingSquare,
                    frontSquare
                )
                : 8;

        const distanceToPromotion =
            this.squareDistance(
                enemyKingSquare,
                promotionSquare
            );

        if (
            distanceToFront <= 1 ||
            distanceToPromotion <= 1
        ) {
            bonus += Eval.PROMOTION_ENEMY_KING_NEAR;
        }

        //----------------------------------
        // Offside enemy knight
        //
        // Knights are notoriously poor at stopping a far-
        // advanced passed pawn once they drift too far from
        // the promotion corridor. Reward the passer if an
        // enemy knight is far from BOTH the next-step square
        // and the promotion square, and also attacks neither.
        //
        // The threshold is intentionally conservative: the
        // knight has to be genuinely remote, not merely one
        // move away from helping.
        //----------------------------------

        for (
            const knightSquare of (
                white
                    ? this.board.blackPieces.knights
                    : this.board.whitePieces.knights
            )
        ) {

            const distanceSum =
                this.squareDistance(
                    knightSquare,
                    frontSquare
                ) +
                this.squareDistance(
                    knightSquare,
                    promotionSquare
                );

            if (distanceSum <= 8) {
                continue;
            }

            const knightAttacksFront =
                this.knightAttacksSquare(
                    knightSquare,
                    frontSquare
                );

            const knightAttacksPromotion =
                this.knightAttacksSquare(
                    knightSquare,
                    promotionSquare
                );

            if (
                !knightAttacksFront &&
                !knightAttacksPromotion
            ) {
                bonus +=
                    Eval.PROMOTION_ENEMY_KNIGHT_OFFSIDE;
            }

        }

        return Math.max(0, bonus);

    }

    evaluateStopperQuality(square, white) {

        const rankIndex = square >> 3;

        const advancement = white
            ? 8 - rankIndex
            : rankIndex + 1;

        if (advancement < 5) {
            return 0;
        }

        const step = white ? -8 : 8;

        const frontSquare = square + step;

        if (frontSquare < 0 || frontSquare > 63) {
            return 0;
        }

        const promotionSquare = white
            ? (square & 7)
            : 56 + (square & 7);

        const secondSquare =
            frontSquare === promotionSquare
                ? -1
                : frontSquare + step;

        const defenderWhite = !white;

        const defenderPieces = defenderWhite
            ? this.board.whitePieces
            : this.board.blackPieces;

        const nonPawnMaterial =
            this.nonPawnMaterialCount();

        const hasStopperPiece =
            defenderPieces.rooks.length > 0 ||
            (
                nonPawnMaterial <= 2 &&
                (
                    defenderPieces.pawns.length > 0 ||
                    defenderPieces.knights.length > 0 ||
                    defenderPieces.bishops.length > 0
                )
            );

        if (!hasStopperPiece) {
            return 0;
        }

        const resources =
            this.collectStopperResources(
                square,
                frontSquare,
                secondSquare,
                promotionSquare,
                defenderWhite
            );

        let score = 0;

        if (resources.blockade) {
            score -= Eval.STOPPER_BLOCKADE;
        }

        score -=
            Math.min(resources.frontControl, 2) *
            Eval.STOPPER_FRONT_CONTROL;

        if (secondSquare >= 0 && secondSquare <= 63) {
            score -=
                Math.min(resources.secondControl, 2) *
                Eval.STOPPER_SECOND_CONTROL;
        }

        score -=
            Math.min(resources.pawnAttack, 2) *
            Eval.STOPPER_ATTACKS_PAWN;

        if (resources.heavySetup) {
            score -= Eval.STOPPER_HEAVY_SETUP;
        }

        const hasRealStopper =
            resources.blockade ||
            resources.frontControl > 0 ||
            resources.secondControl > 0 ||
            resources.pawnAttack > 0;

        if (
            frontSquare !== promotionSquare &&
            resources.hasRook &&
            !hasRealStopper &&
            resources.promotionOnlyControl > 0
        ) {
            score +=
                Math.min(resources.promotionOnlyControl, 2) *
                Eval.STOPPER_FAKE_PROMOTION_CONTROL;
        }

        if (STOPPER_CAP_ON && score < 0) {

            const facts = this.pawnStructureFacts();

            const ownPassed = white
                ? facts.whitePassedSquares
                : facts.blackPassedSquares;

            const phase = this.gamePhase();

            const worth =
                this.evaluatePassedPawnBonus(
                    square, white, phase, ownPassed
                ) +
                this.evaluatePromotionDanger(square, white, phase);

            const floor = -Math.round(
                Math.max(0, worth) * STOPPER_CAP_FRACTION
            );

            if (score < floor) {
                score = floor;
            }

        }

        return white ? score : -score;

    }

    nonPawnMaterialCount() {

        return (
            this.board.whitePieces.knights.length +
            this.board.whitePieces.bishops.length +
            this.board.whitePieces.rooks.length +
            this.board.whitePieces.queens.length +
            this.board.blackPieces.knights.length +
            this.board.blackPieces.bishops.length +
            this.board.blackPieces.rooks.length +
            this.board.blackPieces.queens.length
        );

    }

    collectStopperResources(
        pawnSquare,
        frontSquare,
        secondSquare,
        promotionSquare,
        defenderWhite
    ) {

        const pieces = defenderWhite
            ? this.board.whitePieces
            : this.board.blackPieces;

        const resources = {
            pawnAttack: 0,
            frontControl: 0,
            secondControl: 0,
            promotionControl: 0,
            promotionOnlyControl: 0,
            heavySetup: false,
            hasRook: pieces.rooks.length > 0,
            blockade: this.isNonKingBlockade(
                frontSquare,
                defenderWhite
            )
        };

        for (const square of pieces.pawns) {

            const attacksPawn =
                this.pawnAttacksSquare(
                    square,
                    defenderWhite,
                    pawnSquare
                );

            const controlsFront =
                this.pawnAttacksSquare(
                    square,
                    defenderWhite,
                    frontSquare
                );

            const controlsSecond =
                secondSquare >= 0 &&
                secondSquare <= 63 &&
                this.pawnAttacksSquare(
                    square,
                    defenderWhite,
                    secondSquare
                );

            const controlsPromotion =
                this.pawnAttacksSquare(
                    square,
                    defenderWhite,
                    promotionSquare
                );

            this.accumulateStopperResource(
                resources,
                attacksPawn,
                controlsFront,
                controlsSecond,
                controlsPromotion,
                false
            );

        }

        for (const square of pieces.knights) {

            const attacksPawn =
                this.knightAttacksSquare(
                    square,
                    pawnSquare
                );

            const controlsFront =
                this.knightAttacksSquare(
                    square,
                    frontSquare
                );

            const controlsSecond =
                secondSquare >= 0 &&
                secondSquare <= 63 &&
                this.knightAttacksSquare(
                    square,
                    secondSquare
                );

            const controlsPromotion =
                this.knightAttacksSquare(
                    square,
                    promotionSquare
                );

            this.accumulateStopperResource(
                resources,
                attacksPawn,
                controlsFront,
                controlsSecond,
                controlsPromotion,
                false
            );

        }

        for (const square of pieces.bishops) {

            const attacksPawn =
                this.bishopAttacksSquare(
                    square,
                    pawnSquare
                );

            const controlsFront =
                this.bishopAttacksSquare(
                    square,
                    frontSquare
                );

            const controlsSecond =
                secondSquare >= 0 &&
                secondSquare <= 63 &&
                this.bishopAttacksSquare(
                    square,
                    secondSquare
                );

            const controlsPromotion =
                this.bishopAttacksSquare(
                    square,
                    promotionSquare
                );

            this.accumulateStopperResource(
                resources,
                attacksPawn,
                controlsFront,
                controlsSecond,
                controlsPromotion,
                false
            );

        }

        for (const square of pieces.rooks) {

            const attacksPawn =
                this.rookAttacksSquare(
                    square,
                    pawnSquare
                );

            const controlsFront =
                this.rookAttacksSquare(
                    square,
                    frontSquare
                );

            const controlsSecond =
                secondSquare >= 0 &&
                secondSquare <= 63 &&
                this.rookAttacksSquare(
                    square,
                    secondSquare
                );

            const controlsPromotion =
                this.rookAttacksSquare(
                    square,
                    promotionSquare
                );

            this.accumulateStopperResource(
                resources,
                attacksPawn,
                controlsFront,
                controlsSecond,
                controlsPromotion,
                true
            );

        }

        for (const square of pieces.queens) {

            const attacksPawn =
                this.queenAttacksSquare(
                    square,
                    pawnSquare
                );

            const controlsFront =
                this.queenAttacksSquare(
                    square,
                    frontSquare
                );

            const controlsSecond =
                secondSquare >= 0 &&
                secondSquare <= 63 &&
                this.queenAttacksSquare(
                    square,
                    secondSquare
                );

            const controlsPromotion =
                this.queenAttacksSquare(
                    square,
                    promotionSquare
                );

            this.accumulateStopperResource(
                resources,
                attacksPawn,
                controlsFront,
                controlsSecond,
                controlsPromotion,
                true
            );

        }

        return resources;

    }

    accumulateStopperResource(
        resources,
        attacksPawn,
        controlsFront,
        controlsSecond,
        controlsPromotion,
        heavy
    ) {

        if (attacksPawn) {
            resources.pawnAttack++;
        }

        if (controlsFront) {
            resources.frontControl++;
        }

        if (controlsSecond) {
            resources.secondControl++;
        }

        if (controlsPromotion) {
            resources.promotionControl++;
        }

        const real =
            attacksPawn ||
            controlsFront ||
            controlsSecond;

        if (!real && controlsPromotion) {
            resources.promotionOnlyControl++;
        }

        if (heavy && controlsPromotion && (controlsFront || controlsSecond)) {
            resources.heavySetup = true;
        }

    }

    isNonKingBlockade(square, white) {

        const piece =
            this.board.pieceAt(square);

        if (piece === Piece.EMPTY) {
            return false;
        }

        if (white) {
            return piece > 0 && piece !== Piece.WK;
        }

        return piece < 0 && piece !== Piece.BK;

    }

    pawnAttacksSquare(fromSquare, white, targetSquare) {

        if (targetSquare < 0 || targetSquare > 63) {
            return false;
        }

        const delta = targetSquare - fromSquare;

        return white
            ? delta === -7 || delta === -9
            : delta === 7 || delta === 9;

    }

    bishopAttacksSquare(fromSquare, targetSquare) {

        return this.sliderAttacksSquare(
            fromSquare,
            targetSquare,
            [[-1, -1], [-1, 1], [1, -1], [1, 1]]
        );

    }

    rookAttacksSquare(fromSquare, targetSquare) {

        return this.sliderAttacksSquare(
            fromSquare,
            targetSquare,
            [[-1, 0], [1, 0], [0, -1], [0, 1]]
        );

    }

    queenAttacksSquare(fromSquare, targetSquare) {

        return (
            this.bishopAttacksSquare(
                fromSquare,
                targetSquare
            ) ||
            this.rookAttacksSquare(
                fromSquare,
                targetSquare
            )
        );

    }

    sliderAttacksSquare(fromSquare, targetSquare, directions) {

        const fromRank = fromSquare >> 3;
        const fromFile = fromSquare & 7;

        for (const [rankStep, fileStep] of directions) {

            let targetRank = fromRank + rankStep;
            let targetFile = fromFile + fileStep;

            while (
                targetRank >= 0 &&
                targetRank <= 7 &&
                targetFile >= 0 &&
                targetFile <= 7
            ) {

                const square =
                    targetRank * 8 + targetFile;

                if (square === targetSquare) {
                    return true;
                }

                if (this.board.pieceAt(square) !== Piece.EMPTY) {
                    break;
                }

                targetRank += rankStep;
                targetFile += fileStep;

            }

        }

        return false;

    }

    knightAttacksSquare(fromSquare, targetSquare) {

        const fromRank = fromSquare >> 3;
        const fromFile = fromSquare & 7;

        const targetRank = targetSquare >> 3;
        const targetFile = targetSquare & 7;

        const rankDelta =
            Math.abs(fromRank - targetRank);

        const fileDelta =
            Math.abs(fromFile - targetFile);

        return (
            (rankDelta === 2 && fileDelta === 1) ||
            (rankDelta === 1 && fileDelta === 2)
        );

    }

    //----------------------------------
    // Does the enemy of `white` still have a rook? Used only
    // by the lone-runner passed-pawn damping above to keep it
    // scoped to rook endings.
    //----------------------------------

    enemyHasRook(white) {

        return white
            ? this.board.blackPieces.rooks.length > 0
            : this.board.whitePieces.rooks.length > 0;

    }

    //----------------------------------
    // Is `square` defended by a friendly pawn of `white`?
    // A pawn-defended passer is genuinely strong, so the
    // lone-runner damping above excludes it. Only checks the
    // two diagonal defender squares behind the pawn.
    //----------------------------------

    isDefendedByOwnPawn(square, white) {

        const file = square & 7;

        const ownPawn = white
            ? Piece.WP
            : Piece.BP;

        if (white) {

            if (file > 0 &&
                this.board.pieceAt(square + 7) === ownPawn) {
                return true;
            }

            if (file < 7 &&
                this.board.pieceAt(square + 9) === ownPawn) {
                return true;
            }

        }
        else {

            if (file < 7 &&
                this.board.pieceAt(square - 7) === ownPawn) {
                return true;
            }

            if (file > 0 &&
                this.board.pieceAt(square - 9) === ownPawn) {
                return true;
            }

        }

        return false;

    }

    //----------------------------------
    // Game Phase
    //----------------------------------

    //----------------------------------
    // Lone-King Mop-Up
    //
    // See Eval.MOPUP_* in evalconstants.js for the full
    // rationale. White-relative like every other term: positive
    // favors White. Detection is piece-list based and cheap;
    // the term is exactly zero unless one side is a bare king
    // and the other has a rook or queen.
    //----------------------------------

    evaluateLoneKingMopUp() {

        const white = this.board.whitePieces;
        const black = this.board.blackPieces;

        const whiteBare =
            white.pawns.length === 0 &&
            white.knights.length === 0 &&
            white.bishops.length === 0 &&
            white.rooks.length === 0 &&
            white.queens.length === 0;

        const blackBare =
            black.pawns.length === 0 &&
            black.knights.length === 0 &&
            black.bishops.length === 0 &&
            black.rooks.length === 0 &&
            black.queens.length === 0;

        if (whiteBare === blackBare) {

            //----------------------------------
            // Both bare (K vs K) or neither bare:
            // the term does not apply.
            //----------------------------------

            return 0;

        }

        const winnerHasMatingMaterial =
            whiteBare
                ? black.rooks.length > 0 || black.queens.length > 0
                : white.rooks.length > 0 || white.queens.length > 0;

        if (!winnerHasMatingMaterial) {
            return 0;
        }

        const bareKing =
            whiteBare
                ? this.board.whiteKing
                : this.board.blackKing;

        const strongKing =
            whiteBare
                ? this.board.blackKing
                : this.board.whiteKing;

        const bareFile = bareKing & 7;
        const bareRank = bareKing >> 3;

        const strongFile = strongKing & 7;
        const strongRank = strongKing >> 3;

        //----------------------------------
        // Doubled center Manhattan distance of the bare king
        // (2 at the four center squares, 14 in the corners),
        // and plain Manhattan distance between the kings
        // (2..14). Both integers, no allocation.
        //----------------------------------

        const centerDistance2 =
            Math.abs(2 * bareFile - 7) +
            Math.abs(2 * bareRank - 7);

        const kingDistance =
            Math.abs(bareFile - strongFile) +
            Math.abs(bareRank - strongRank);

        const mopUp =
            Eval.MOPUP_EDGE * centerDistance2 +
            Eval.MOPUP_CLOSE * (14 - kingDistance);

        //----------------------------------
        // Positive favors the side doing the mating.
        //----------------------------------

        return whiteBare ? -mopUp : mopUp;

    }

    gamePhase() {

        // C2: incremental (board.phaseUnits = 4Q + 2R + B + N over
        // both sides, kept through addPiece/removePiece). Same value
        // as the old list-length count, clamped to 0..24.
        const units = this.board.phaseUnits;

        return units > 24 ? 24 : (units < 0 ? 0 : units);

    }

    // Reference (pre-C2) phase count, kept for the equivalence test.
    gamePhaseFromLists() {

        let phase = 24;

        phase -= this.board.whitePieces.queens.length * 4;
        phase -= this.board.blackPieces.queens.length * 4;

        phase -= this.board.whitePieces.rooks.length * 2;
        phase -= this.board.blackPieces.rooks.length * 2;

        phase -= this.board.whitePieces.bishops.length;
        phase -= this.board.blackPieces.bishops.length;

        phase -= this.board.whitePieces.knights.length;
        phase -= this.board.blackPieces.knights.length;

        if (phase < 0)
            phase = 0;

        if (phase > 24)
            phase = 24;

        return 24 - phase;

    }

    debugKnightPST() {

        console.table({

            b1: KnightTable[mirror(57)],
            c3: KnightTable[mirror(42)],
            a3: KnightTable[mirror(40)],

            g1: KnightTable[mirror(62)],
            f3: KnightTable[mirror(45)],
            h3: KnightTable[mirror(47)]

        });

    }

    debugEvaluation() {

        return this.evaluate();

    }

    //----------------------------------
    // Opening Principles
    //----------------------------------

    evaluateOpeningPrinciples() {

        // Opening only.
        if (!this.isOpening()) {
            return 0;
        }

        let score = 0;

        //----------------------------------
        // Early rooks (only if undeveloped pieces remain)
        //----------------------------------

        const whiteStillDeveloping =
            this.board.pieceAt(58) === Piece.WB ||
            this.board.pieceAt(61) === Piece.WB ||
            this.board.pieceAt(57) === Piece.WN ||
            this.board.pieceAt(62) === Piece.WN;

        if (
            whiteStillDeveloping &&
            !this.isCastled(true)
        ) {

            if (this.board.pieceAt(56) !== Piece.WR) {
                score += Eval.EARLY_ROOK;
            }

            if (this.board.pieceAt(63) !== Piece.WR) {
                score += Eval.EARLY_ROOK;
            }
        }

        const blackStillDeveloping =
            this.board.pieceAt(2) === Piece.BB ||
            this.board.pieceAt(5) === Piece.BB ||
            this.board.pieceAt(1) === Piece.BN ||
            this.board.pieceAt(6) === Piece.BN;

        if (
            blackStillDeveloping &&
            !this.isCastled(false)
        ) {

            if (this.board.pieceAt(0) !== Piece.BR) {
                score -= Eval.EARLY_ROOK;
            }

            if (this.board.pieceAt(7) !== Piece.BR) {
                score -= Eval.EARLY_ROOK;
            }
        }

        return score;

    }

    evaluatePawnShield() {

        const phase = this.gamePhase();

        if (phase === 0) {
            return 0;
        }

        const whiteShield =
            this.evaluatePawnShieldForSide(true);

        const blackShield =
            this.evaluatePawnShieldForSide(false);

        return Math.round(
            (whiteShield - blackShield) *
            phase / 24
        );

    }

    evaluatePawnShieldForSide(white) {

        if (!this.isCastled(white)) {
            return 0;
        }

        const kingSquare = white
            ? this.board.whiteKing
            : this.board.blackKing;

        const pawn = white
            ? Piece.WP
            : Piece.BP;

        const homeStart = white
            ? (kingSquare === 62 ? 53 : 49)
            : (kingSquare === 6 ? 13 : 9);

        const advancedStart = white
            ? homeStart - 8
            : homeStart + 8;

        let score = 0;

        for (let offset = 0; offset < 3; offset++) {

            if (
                this.board.pieceAt(homeStart + offset) === pawn
            ) {
                continue;
            }

            if (
                this.board.pieceAt(advancedStart + offset) === pawn
            ) {
                score += Eval.KING_SHIELD_ADVANCED;
            }
            else {
                score += Eval.KING_SHIELD_MISSING;
            }

        }

        return score;

    }

    //----------------------------------
    // King safety (idea 8, reworked for
    // EVAL_GAPS candidate #3)
    //
    // No phase gate any more: the old
    // `phase < 8` cut-off made the term
    // exactly 0 in every endgame, so
    // endgame king danger (exposed king,
    // no flight squares) was completely
    // unscored. The old `phase / 24`
    // scaling is replaced by a taper with
    // tunable MG/EG scalars, so the tune
    // decides how much of the term survives
    // into the endgame instead of the
    // scaling deciding it a priori.
    //
    // A single attacker now counts too, at
    // KING_ATTACK_SINGLE_SCALE of the
    // multi-attacker value: a lone queen
    // on the king zone is real danger, it
    // just is not a mating net yet.
    //
    // The value is tapered MG -> EG with
    // taperSym over the already-multiplied
    // totals (one rounding, like the C2
    // piece-square sums), so the linear
    // Texel model reproduces it to within
    // 0.5 cp and a colour flip negates it
    // exactly.
    //----------------------------------

    evaluateKingSafety() {

        // All four scalars 0 (ksafety0): the term is identically 0,
        // so skip the attack/exposure scans (they cost real time in
        // every eval). kingSafetyValues() stays available to the
        // tuner and the Lab (Codex review 2026-12-10).
        if (
            Eval.KING_ATTACK_MG === 0 &&
            Eval.KING_ATTACK_EG === 0 &&
            Eval.KING_EXPOSURE_MG === 0 &&
            Eval.KING_EXPOSURE_EG === 0
        ) {
            return 0;
        }

        const phase = this.gamePhase();

        const values = this.kingSafetyValues();

        const attack =
            values.attack.white - values.attack.black;

        const exposure =
            values.exposure.white - values.exposure.black;

        const mg =
            Eval.KING_EXPOSURE_MG * exposure -
            Eval.KING_ATTACK_MG * attack;

        const eg =
            Eval.KING_EXPOSURE_EG * exposure -
            Eval.KING_ATTACK_EG * attack;

        return taperSym(mg, eg, phase);

    }

    //----------------------------------
    // Read-only king-safety components.
    // The tuner needs the attack and
    // exposure parts separately (they get
    // their own MG/EG scalars); the caller
    // takes white minus black.
    //----------------------------------

    kingSafetyValues() {

        return {

            attack: {
                white: this.evaluateKingAttackForSide(true),
                black: this.evaluateKingAttackForSide(false)
            },

            exposure: {
                white: this.evaluateKingExposureForSide(true),
                black: this.evaluateKingExposureForSide(false)
            }

        };

    }

    //----------------------------------
    // King attack units (idea 8)
    //
    // Danger to one side's king from enemy
    // pieces attacking the king zone plus an
    // enemy pawn storm. Positive = danger to
    // that side's king, so evaluateKingSafety()
    // subtracts it. A single attacker counts
    // at KING_ATTACK_SINGLE_SCALE of the
    // multi-attacker value; the pawn-storm
    // term always applies.
    //----------------------------------

    evaluateKingAttackForSide(white) {

        let score = this.evaluateKingPawnStorm(white);

        const attack =
            this.countKingZoneAttacks(white);

        if (attack.attackers === 0) {
            return score;
        }

        const table = Eval.KING_ATTACK_TABLE;

        const index = Math.min(
            attack.weight,
            table.length - 1
        );

        let pieceAttack =
            table[index] +
            attack.attackedCount *
                Eval.KING_ATTACK_PER_SQUARE;

        if (attack.attackers === 1) {
            pieceAttack *= Eval.KING_ATTACK_SINGLE_SCALE;
        }

        return score + pieceAttack;

    }

    //----------------------------------
    // King zone: the king square, its eight
    // neighbours, and the three squares one
    // rank further forward.
    //----------------------------------

    kingZoneSquares(kingSquare, white) {

        const rank = kingSquare >> 3;
        const file = kingSquare & 7;

        const forward = white ? -1 : 1;

        const zone = [];

        for (let rankStep = -1; rankStep <= 1; rankStep++) {

            for (let fileStep = -1; fileStep <= 1; fileStep++) {

                const targetRank = rank + rankStep;
                const targetFile = file + fileStep;

                if (
                    targetRank < 0 || targetRank > 7 ||
                    targetFile < 0 || targetFile > 7
                ) {
                    continue;
                }

                zone.push(targetRank * 8 + targetFile);

            }

        }

        const farRank = rank + 2 * forward;

        if (farRank >= 0 && farRank <= 7) {

            for (let fileStep = -1; fileStep <= 1; fileStep++) {

                const targetFile = file + fileStep;

                if (targetFile < 0 || targetFile > 7) {
                    continue;
                }

                zone.push(farRank * 8 + targetFile);

            }

        }

        return zone;

    }

    //----------------------------------
    // Count distinct enemy pieces (N/B/R/Q)
    // attacking the king zone, their summed
    // weight (N 2, B 2, R 3, Q 5), and how
    // many zone squares they attack between
    // them. Knights jump; sliders are
    // blocked by the first occupied square.
    //----------------------------------

    countKingZoneAttacks(white) {

        const kingSquare = white
            ? this.board.whiteKing
            : this.board.blackKing;

        const zone = new Set(
            this.kingZoneSquares(kingSquare, white)
        );

        const enemy = white
            ? this.board.blackPieces
            : this.board.whitePieces;

        const attacked = new Set();

        let attackers = 0;
        let weight = 0;

        for (const square of enemy.knights) {

            const knightRank = square >> 3;
            const knightFile = square & 7;

            let hit = false;

            for (const [rankOffset, fileOffset] of KNIGHT_MOBILITY_OFFSETS) {

                const targetRank = knightRank + rankOffset;
                const targetFile = knightFile + fileOffset;

                if (
                    targetRank < 0 || targetRank > 7 ||
                    targetFile < 0 || targetFile > 7
                ) {
                    continue;
                }

                const target = targetRank * 8 + targetFile;

                if (zone.has(target)) {
                    attacked.add(target);
                    hit = true;
                }

            }

            if (hit) {
                attackers++;
                weight += 2;
            }

        }

        const sliders = [
            [enemy.bishops, BISHOP_MOBILITY_DIRECTIONS, 2],
            [enemy.rooks, ROOK_MOBILITY_DIRECTIONS, 3],
            [enemy.queens, QUEEN_MOBILITY_DIRECTIONS, 5]
        ];

        for (const [pieces, directions, pieceWeight] of sliders) {

            for (const square of pieces) {

                const pieceRank = square >> 3;
                const pieceFile = square & 7;

                let hit = false;

                for (const [rankStep, fileStep] of directions) {

                    let targetRank = pieceRank + rankStep;
                    let targetFile = pieceFile + fileStep;

                    while (
                        targetRank >= 0 && targetRank <= 7 &&
                        targetFile >= 0 && targetFile <= 7
                    ) {

                        const target =
                            targetRank * 8 + targetFile;

                        const targetPiece =
                            this.board.pieceAt(target);

                        if (targetPiece === Piece.EMPTY) {

                            if (zone.has(target)) {
                                attacked.add(target);
                                hit = true;
                            }

                        }

                        else {

                            if (zone.has(target)) {
                                attacked.add(target);
                                hit = true;
                            }

                            break;

                        }

                        targetRank += rankStep;
                        targetFile += fileStep;

                    }

                }

                if (hit) {
                    attackers++;
                    weight += pieceWeight;
                }

            }

        }

        return {
            attackers,
            weight,
            attackedCount: attacked.size
        };

    }

    //----------------------------------
    // Pawn storm (idea 8): enemy pawns on
    // the king's file or an adjacent file
    // that have advanced to the 5th rank or
    // beyond (from their own side).
    //----------------------------------

    evaluateKingPawnStorm(white) {

        const kingSquare = white
            ? this.board.whiteKing
            : this.board.blackKing;

        const kingFile = kingSquare & 7;

        const enemyPawns = white
            ? this.board.blackPieces.pawns
            : this.board.whitePieces.pawns;

        let score = 0;

        for (const square of enemyPawns) {

            const file = square & 7;

            if (Math.abs(file - kingFile) > 1) {
                continue;
            }

            const rank = square >> 3;

            const advancement = white
                ? rank - 1
                : 6 - rank;

            if (
                advancement >= 2 &&
                advancement <
                    Eval.PAWN_STORM_BY_ADVANCEMENT.length
            ) {
                score +=
                    Eval.PAWN_STORM_BY_ADVANCEMENT[advancement];
            }

        }

        return score;

    }

    evaluateKingExposureForSide(white) {

        const enemyHeavyPieces = white
            ? this.board.blackPieces.queens.length +
                this.board.blackPieces.rooks.length
            : this.board.whitePieces.queens.length +
                this.board.whitePieces.rooks.length;

        if (enemyHeavyPieces === 0) {
            return 0;
        }

        const kingSquare = white
            ? this.board.whiteKing
            : this.board.blackKing;

        const homeSquare = white
            ? 60
            : 4;

        let score =
            this.evaluateCentralLineExposureForSide(white);

        if (
            kingSquare === homeSquare ||
            this.isCastled(white) ||
            !this.hasCastledRookStructure(white)
        ) {
            return score;
        }

        return score + Eval.KING_EXPOSED;

    }

    evaluateCentralLineExposureForSide(white) {

        if (this.isCastled(white)) {
            return 0;
        }

        const kingSquare = white
            ? this.board.whiteKing
            : this.board.blackKing;

        const kingFile = kingSquare & 7;

        if (kingFile < 3 || kingFile > 5) {
            return 0;
        }

        const enemyHasLinePressure = white
            ? this.board.blackPieces.queens.length > 0 ||
                this.board.blackPieces.rooks.length > 0
            : this.board.whitePieces.queens.length > 0 ||
                this.board.whitePieces.rooks.length > 0;

        if (!enemyHasLinePressure) {
            return 0;
        }

        if (this.isFileLaneBlockedByFriendlyPiece(white, kingFile)) {
            return 0;
        }

        const ownPawns = white
            ? this.board.whitePieces.pawns
            : this.board.blackPieces.pawns;

        const enemyPawns = white
            ? this.board.blackPieces.pawns
            : this.board.whitePieces.pawns;

        const ownPawnPresent =
            ownPawns.some(square => (square & 7) === kingFile);

        if (ownPawnPresent) {
            return 0;
        }

        const enemyPawnPresent =
            enemyPawns.some(square => (square & 7) === kingFile);

        return enemyPawnPresent
            ? Eval.CENTER_FILE_SEMI_OPEN
            : Eval.CENTER_FILE_OPEN;

    }

    isFileLaneBlockedByFriendlyPiece(white, file) {

        const kingSquare = white
            ? this.board.whiteKing
            : this.board.blackKing;

        const direction = white ? -8 : 8;

        for (
            let square = kingSquare + direction;
            square >= 0 && square < 64;
            square += direction
        ) {

            if ((square & 7) !== file) {
                break;
            }

            const piece =
                this.board.pieceAt(square);

            if (piece === Piece.EMPTY) {
                continue;
            }

            return white
                ? piece > 0
                : piece < 0;

        }

        return false;

    }

    hasCastledRookStructure(white) {

        if (white) {

            const kingSideCastle =
                this.board.pieceAt(61) === Piece.WR &&
                this.board.pieceAt(63) !== Piece.WR;

            const queenSideCastle =
                this.board.pieceAt(59) === Piece.WR &&
                this.board.pieceAt(56) !== Piece.WR;

            return kingSideCastle || queenSideCastle;

        }

        const kingSideCastle =
            this.board.pieceAt(5) === Piece.BR &&
            this.board.pieceAt(7) !== Piece.BR;

        const queenSideCastle =
            this.board.pieceAt(3) === Piece.BR &&
            this.board.pieceAt(0) !== Piece.BR;

        return kingSideCastle || queenSideCastle;

    }

    evaluateCastlingUrgency() {

        const components =
            this.evaluateCastlingUrgencyComponents();

        return {

            liveReadiness:
                components.liveReadiness,

            castlingCompleteHistory:
                components.castlingCompleteHistory,

            castlingAbortedHistory:
                components.castlingAbortedHistory,

            castlingHistoricalTotal:
                components.castlingHistoricalTotal,

            total:
                components.total

        };

    }

    evaluateCastlingUrgencyComponents() {

        if (!this.shouldEvaluateCastlingUrgency()) {
            return {
                liveReadiness: 0,
                castlingCompleteHistory: 0,
                castlingAbortedHistory: 0,
                castlingHistoricalTotal: 0,
                total: 0
            };
        }

        let liveReadiness = 0;
        let castlingCompleteHistory = 0;
        let castlingAbortedHistory = 0;

        const whiteDevelopmentStarted =
            this.board.pieceAt(57) !== Piece.WN ||
            this.board.pieceAt(62) !== Piece.WN ||
            this.board.pieceAt(58) !== Piece.WB ||
            this.board.pieceAt(61) !== Piece.WB;

        if (this.isCastled(true)) {
            castlingCompleteHistory +=
                Eval.CASTLING_COMPLETE;
        }
        else if (this.board.whiteKing !== 60) {

            castlingAbortedHistory +=
                this.castlingAbortedValue(true);

        }
        else if (whiteDevelopmentStarted) {

            const readiness =
                this.castlingLaneStatus(true);

            if (readiness === 2) {
                liveReadiness +=
                    Eval.CASTLING_READY;
            }
            else if (readiness === 1) {
                liveReadiness +=
                    Eval.CASTLING_PARTIAL;
            }

        }

        const blackDevelopmentStarted =
            this.board.pieceAt(1) !== Piece.BN ||
            this.board.pieceAt(6) !== Piece.BN ||
            this.board.pieceAt(2) !== Piece.BB ||
            this.board.pieceAt(5) !== Piece.BB;

        if (this.isCastled(false)) {
            castlingCompleteHistory -=
                Eval.CASTLING_COMPLETE;
        }
        else if (this.board.blackKing !== 4) {

            castlingAbortedHistory -=
                this.castlingAbortedValue(false);

        }
        else if (blackDevelopmentStarted) {

            const readiness =
                this.castlingLaneStatus(false);

            if (readiness === 2) {
                liveReadiness -=
                    Eval.CASTLING_READY;
            }
            else if (readiness === 1) {
                liveReadiness -=
                    Eval.CASTLING_PARTIAL;
            }

        }

        const castlingHistoricalTotal =
            castlingCompleteHistory +
            castlingAbortedHistory;

        return {
            liveReadiness,
            castlingCompleteHistory,
            castlingAbortedHistory,
            castlingHistoricalTotal,
            total:
                liveReadiness +
                castlingHistoricalTotal
        };

    }

    //----------------------------------
    // Castle-history fix (castlefix)
    //
    // The old history term scores ANY king that is neither on its
    // home square nor on g1/c1 as "castling aborted" (-60), so a
    // castled king that steps to h1, or is dragged to f2 by a
    // sacrifice (...Nxf2 Rxf2 Bxf2+ Kxf2), swings 78cp against its
    // side -- the sac looked almost a pawn better than it is.
    // With the fix, a king on its own wing's first two ranks whose
    // corner rook has already left the corner (it castled, or that
    // rook is gone) is treated as a castled-type king, not an aborted
    // one: g2/h1/h2 and a1/b1/a2/b2 (and c2) score CASTLE_FIX_WING
    // (-15), f1/f2 and d1/d2 score CASTLE_FIX_DISPLACED (-30), instead
    // of -60. Values from Stockfish static agreement on 1,500 self-play
    // positions with such kings (wing kings: Coach too harsh by ~30cp;
    // f/d-file kings: SF agrees they are worse, so only halved). A king that walks
    // off e1 while its corner rook still sits at home (Kf1/Kd8 king
    // walks) keeps the full aborted penalty. Actual shelter is still
    // judged by the king-safety terms.
    // COACH_CASTLE_HISTORY_FIX=0 restores the old scoring exactly.
    //----------------------------------

    static CASTLE_HISTORY_FIX =
        typeof process === "undefined" ||
        process.env?.COACH_CASTLE_HISTORY_FIX !== "0";

    static CASTLE_FIX_WING =
        (typeof process !== "undefined" &&
            process.env?.COACH_CASTLE_FIX_WING !== undefined)
            ? Number(process.env.COACH_CASTLE_FIX_WING)
            : -15;   // default

    static CASTLE_FIX_DISPLACED =
        (typeof process !== "undefined" &&
            process.env?.COACH_CASTLE_FIX_DISPLACED !== undefined)
            ? Number(process.env.COACH_CASTLE_FIX_DISPLACED)
            : -30;   // default

    castlingAbortedValue(white) {

        if (!Evaluation.CASTLE_HISTORY_FIX) {
            return Eval.CASTLING_ABORTED;
        }

        const king = white
            ? this.board.whiteKing
            : this.board.blackKing;

        // Relative rank 0 = own back rank, 1 = second rank.
        const rank = white
            ? 7 - (king >> 3)
            : (king >> 3);

        if (rank > 1) {
            return Eval.CASTLING_ABORTED;
        }

        const file = king & 7;
        const rook = white ? Piece.WR : Piece.BR;
        const back = white ? 56 : 0;

        if (file >= 5) {

            // Kingside: corner rook must have left h1/h8.
            if (this.board.pieceAt(back + 7) === rook) {
                return Eval.CASTLING_ABORTED;
            }

            return file === 5
                ? Evaluation.CASTLE_FIX_DISPLACED
                : Evaluation.CASTLE_FIX_WING;

        }

        if (file <= 3) {

            // Queenside: corner rook must have left a1/a8.
            if (this.board.pieceAt(back) === rook) {
                return Eval.CASTLING_ABORTED;
            }

            return file === 3
                ? Evaluation.CASTLE_FIX_DISPLACED
                : Evaluation.CASTLE_FIX_WING;

        }

        return Eval.CASTLING_ABORTED;

    }

    shouldEvaluateCastlingUrgency() {

        if (this.isOpening()) {
            return true;
        }

        const rights = this.board.castlingRights;

        if (
            rights.whiteKingSide ||
            rights.whiteQueenSide ||
            rights.blackKingSide ||
            rights.blackQueenSide
        ) {
            return true;
        }

        const phase = this.gamePhase();

        if (phase < 8) {
            return false;
        }

        const whiteAbandoned =
            !this.isCastled(true) &&
            this.board.whiteKing !== 60;

        const blackAbandoned =
            !this.isCastled(false) &&
            this.board.blackKing !== 4;

        return whiteAbandoned || blackAbandoned;

    }

    castlingLaneStatus(white) {

        const rights = this.board.castlingRights;
        let status = 0;

        const kingSide = white
            ? rights.whiteKingSide
            : rights.blackKingSide;

        if (kingSide) {

            const first = white ? 61 : 5;
            const second = white ? 62 : 6;

            const clear =
                (this.board.pieceAt(first) === Piece.EMPTY ? 1 : 0) +
                (this.board.pieceAt(second) === Piece.EMPTY ? 1 : 0);

            if (clear === 2) {
                return 2;
            }

            if (clear > 0) {
                status = 1;
            }

        }

        const queenSide = white
            ? rights.whiteQueenSide
            : rights.blackQueenSide;

        if (queenSide) {

            const first = white ? 57 : 1;
            const second = white ? 58 : 2;
            const third = white ? 59 : 3;

            const clear =
                (this.board.pieceAt(first) === Piece.EMPTY ? 1 : 0) +
                (this.board.pieceAt(second) === Piece.EMPTY ? 1 : 0) +
                (this.board.pieceAt(third) === Piece.EMPTY ? 1 : 0);

            if (clear === 3) {
                return 2;
            }

            if (clear > 0) {
                status = 1;
            }

        }

        return status;

    }

    isCastled(white) {

        if (white) {
            return (
                this.board.whiteKing === 62 ||
                this.board.whiteKing === 58
            );
        }

        return (
            this.board.blackKing === 6 ||
            this.board.blackKing === 2
        );

    }

    hasConnectedRooks(white) {

        const rooks = white
            ? this.board.whitePieces.rooks
            : this.board.blackPieces.rooks;

        if (rooks.length < 2) {
            return false;
        }

        for (let i = 0; i < rooks.length - 1; i++) {

            for (let j = i + 1; j < rooks.length; j++) {

                const first = rooks[i];
                const second = rooks[j];

                const sameRank =
                    (first >> 3) === (second >> 3);

                const sameFile =
                    (first & 7) === (second & 7);

                if (!sameRank && !sameFile) {
                    continue;
                }

                const step = sameRank
                    ? (first < second ? 1 : -1)
                    : (first < second ? 8 : -8);

                let clear = true;

                for (
                    let square = first + step;
                    square !== second;
                    square += step
                ) {

                    if (
                        this.board.pieceAt(square) !==
                        Piece.EMPTY
                    ) {

                        clear = false;
                        break;

                    }

                }

                if (clear) {
                    return true;
                }

            }

        }

        return false;

    }

    evaluateQueenDiscipline() {

        let score = 0;

        const whiteDevelopmentIncomplete =
            this.board.pieceAt(57) === Piece.WN ||
            this.board.pieceAt(62) === Piece.WN ||
            this.board.pieceAt(58) === Piece.WB ||
            this.board.pieceAt(61) === Piece.WB;

        const whiteCastled =
            this.isCastled(true);

        const whiteQueenMoved =
            this.board.whitePieces.queens.length > 0 &&
            this.board.pieceAt(59) !== Piece.WQ;

        if (
            whiteQueenMoved &&
            whiteDevelopmentIncomplete &&
            !whiteCastled
        ) {
            score += Eval.QUEEN_DISCIPLINE;

        }

        const blackDevelopmentIncomplete =
            this.board.pieceAt(1) === Piece.BN ||
            this.board.pieceAt(6) === Piece.BN ||
            this.board.pieceAt(2) === Piece.BB ||
            this.board.pieceAt(5) === Piece.BB;

        const blackCastled =
            this.isCastled(false);

        const blackQueenMoved =
            this.board.blackPieces.queens.length > 0 &&
            this.board.pieceAt(3) !== Piece.BQ;

        if (
            blackQueenMoved &&
            blackDevelopmentIncomplete &&
            !blackCastled
        ) {
            score -= Eval.QUEEN_DISCIPLINE;

        }

        return score;

    }

    isOpening() {

        // Stay in the opening while at least one
        // minor piece remains on its starting square.

        return (
            this.board.pieceAt(57) === Piece.WN ||
            this.board.pieceAt(62) === Piece.WN ||
            this.board.pieceAt(58) === Piece.WB ||
            this.board.pieceAt(61) === Piece.WB ||

            this.board.pieceAt(1) === Piece.BN ||
            this.board.pieceAt(6) === Piece.BN ||
            this.board.pieceAt(2) === Piece.BB ||
            this.board.pieceAt(5) === Piece.BB
        );

    }

    evaluateCenterOccupation() {

        let score = 0;

        //----------------------------------
        // White
        //----------------------------------

        if (this.board.pieceAt(36) === Piece.WP) { // e4
            score += Eval.CENTER_PAWN;
        }

        if (this.board.pieceAt(35) === Piece.WP) { // d4
            score += Eval.CENTER_PAWN;
        }

        //----------------------------------
        // Black
        //----------------------------------

        if (this.board.pieceAt(28) === Piece.BP) { // e5
            score -= Eval.CENTER_PAWN;
        }

        if (this.board.pieceAt(27) === Piece.BP) { // d5
            score -= Eval.CENTER_PAWN;
        }

        return score;

    }

    evaluateBishopFreedom() {

        let score = 0;

        //----------------------------------
        // White
        //----------------------------------

        // c1 bishop
        if (this.board.pieceAt(50) !== Piece.WP) { // c2 pawn moved
            score += 4;
        }

        if (this.board.pieceAt(51) !== Piece.WP) { // d2 pawn moved
            score += 4;
        }

        // f1 bishop
        if (this.board.pieceAt(52) !== Piece.WP) { // e2 pawn moved
            score += 8;
        }

        if (this.board.pieceAt(53) !== Piece.WP) { // f2 pawn moved
            score += 2;
        }

        //----------------------------------
        // Black
        //----------------------------------

        // c8 bishop
        if (this.board.pieceAt(10) !== Piece.BP) { // c7
            score -= 4;
        }

        if (this.board.pieceAt(11) !== Piece.BP) { // d7
            score -= 4;
        }

        // f8 bishop
        if (this.board.pieceAt(12) !== Piece.BP) { // e7
            score -= 8;
        }

        if (this.board.pieceAt(13) !== Piece.BP) { // f7
            score -= 2;
        }

        return score;

    }

}
