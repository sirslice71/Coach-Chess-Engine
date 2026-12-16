//======================================
// transpositiontable.js
//======================================

import { SearchConstants } from "./searchconstants.js";

//----------------------------------
// TT Flags
//----------------------------------

export const TTFlag = {

    EXACT: 0,

    LOWER: 1,

    UPPER: 2

};

export function isMateScore(score) {

    return (
        Number.isFinite(score) &&
        Math.abs(score) >= SearchConstants.MATE_THRESHOLD &&
        Math.abs(score) <= SearchConstants.MATE
    );

}

//----------------------------------
// TT mate-score normalization
//
// Search returns mate-class scores relative to the current
// root, e.g. "MATE - (rootPlyToMate)" or "-MATE +
// (rootPlyToMate)". The TT must store these in a root-
// independent form so the same position can be reused from a
// different ply later without shifting the mate distance.
//
// For a node searched at ply P:
//
//   winning score  MATE - (P + d)  -> store as  MATE - d
//   losing score  -MATE + (P + d)  -> store as -MATE + d
//
// where d is the number of plies from THIS position to mate.
// Probing inverts that transform back into the node-relative
// score needed for alpha/beta comparisons at the current ply.
//----------------------------------

export function scoreToTT(score, ply) {

    if (!isMateScore(score)) {
        return score;
    }

    return score > 0
        ? score + ply
        : score - ply;

}

export function scoreFromTT(score, ply) {

    if (!isMateScore(score)) {
        return score;
    }

    return score > 0
        ? score - ply
        : score + ply;

}

//==================================
// Transposition Table
//==================================

export default class TranspositionTable {

    //----------------------------------
    // Structure-of-arrays table keyed by the 64-bit Zobrist hash
    // held as two int32 halves (lo, hi). Same entry count and the
    // same always-/depth-/age-replacement rule as the previous
    // Array-of-objects version, so search behaviour is identical;
    // stores no longer allocate and probes no longer touch BigInt.
    // probe()/store() still accept a BigInt hash (tests, tools).
    //----------------------------------

    constructor(sizeMB = 32) {

        this.sizeMB = sizeMB;

        const ENTRY_SIZE = 32;

        const bytes =
            sizeMB * 1024 * 1024;

        let entries = 1;

        while (
            entries * 2 <=
            Math.floor(bytes / ENTRY_SIZE)
        ) {
            entries *= 2;
        }

        this.size = entries;
        this.mask = entries - 1;

        this.keyLo = new Int32Array(entries);
        this.keyHi = new Int32Array(entries);
        this.depths = new Float64Array(entries);
        this.scores = new Float64Array(entries);
        this.flags = new Int8Array(entries);
        this.ages = new Int32Array(entries);
        this.used = new Uint8Array(entries);
        this.moves = new Array(entries).fill(null);

        this.age = 0;

        this.probes = 0;
        this.hits = 0;
        this.stores = 0;

    }

    clear() {

        this.used.fill(0);
        this.moves.fill(null);

        this.probes = 0;
        this.hits = 0;
        this.stores = 0;

        console.log(
            "✓ Transposition Table cleared."
        );

    }

    nextAge() {

        this.age++;

    }

    static split(hash) {
        const v = BigInt.asUintN(64, hash);
        return [Number(v & 0xffffffffn) | 0, Number(v >> 32n) | 0];
    }

    index(hash) {

        return TranspositionTable.split(hash)[0] & this.mask;

    }

    entryAt(index, lo, hi) {

        return {
            hash: (BigInt(hi >>> 0) << 32n) | BigInt(lo >>> 0),
            depth: this.depths[index],
            score: this.scores[index],
            flag: this.flags[index],
            move: this.moves[index],
            age: this.ages[index]
        };

    }

    probeLH(lo, hi) {

        this.probes++;

        const index = lo & this.mask;

        if (
            this.used[index] === 1 &&
            this.keyLo[index] === lo &&
            this.keyHi[index] === hi
        ) {

            this.hits++;

            return {
                depth: this.depths[index],
                score: this.scores[index],
                flag: this.flags[index],
                move: this.moves[index],
                age: this.ages[index]
            };

        }

        return null;

    }

    probe(hash) {

        const [lo, hi] = TranspositionTable.split(hash);
        const entry = this.probeLH(lo, hi);

        if (entry) {
            entry.hash = BigInt.asUintN(64, hash);
        }

        return entry;

    }

    storeLH(
        lo,
        hi,
        depth,
        score,
        flag,
        move
    ) {

        this.stores++;

        const index = lo & this.mask;

        if (
            this.used[index] === 1 &&
            !(this.keyLo[index] === lo && this.keyHi[index] === hi) &&
            !(depth > this.depths[index]) &&
            this.ages[index] === this.age
        ) {
            return;
        }

        this.used[index] = 1;
        this.keyLo[index] = lo;
        this.keyHi[index] = hi;
        this.depths[index] = depth;
        this.scores[index] = score;
        this.flags[index] = flag;
        this.moves[index] = move;
        this.ages[index] = this.age;

    }

    store(
        hash,
        depth,
        score,
        flag,
        move
    ) {

        const [lo, hi] = TranspositionTable.split(hash);
        this.storeLH(lo, hi, depth, score, flag, move);

    }

    stats() {

        let used = 0;

        for (let i = 0; i < this.size; i++)
            if (this.used[i])
                used++;

        return {

            entries: this.size,

            used,

            fill:
                (
                    used /
                    this.size *
                    100
                ).toFixed(2) + "%",

            probes: this.probes,

            hits: this.hits,

            stores: this.stores,

            hitRate:
                this.probes
                    ? (
                        this.hits /
                        this.probes *
                        100
                    ).toFixed(1) + "%"
                    : "0.0%",
                    age: this.age

        };

    }

}
