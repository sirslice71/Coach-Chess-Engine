// Independent reference legal-move generator for invariant tests (C4).
// Written from scratch, shares no code with js/: parses a FEN, generates
// pseudo-legal moves on a plain 64-square array (index 0 = a8, 63 = h1,
// the same square numbering Coach uses), and filters by "own king not
// attacked after the move". Returns keys "from-to-promo" (promo = 0 or
// 2..5 for N/B/R/Q), so it can be compared with Coach's Move objects.

const PIECE = { p: 1, n: 2, b: 3, r: 4, q: 5, k: 6 };

export function parseFen(fen) {
    const [placement, stm, castling, ep] = fen.trim().split(/\s+/);
    const sq = new Array(64).fill(0);
    let i = 0;
    for (const ch of placement) {
        if (ch === "/") continue;
        if (/[1-8]/.test(ch)) { i += Number(ch); continue; }
        const v = PIECE[ch.toLowerCase()];
        sq[i++] = ch === ch.toUpperCase() ? v : -v;
    }
    const epSq = ep && ep !== "-"
        ? (8 - Number(ep[1])) * 8 + (ep.charCodeAt(0) - 97)
        : -1;
    return {
        sq,
        white: stm === "w",
        castle: castling === "-" ? "" : castling,
        ep: epSq
    };
}

const fileOf = s => s & 7;
const rankOf = s => s >> 3; // 0 = rank 8

function onBoard(r, f) { return r >= 0 && r < 8 && f >= 0 && f < 8; }

const KNIGHT = [[-2, -1], [-2, 1], [-1, -2], [-1, 2], [1, -2], [1, 2], [2, -1], [2, 1]];
const KING = [[-1, -1], [-1, 0], [-1, 1], [0, -1], [0, 1], [1, -1], [1, 0], [1, 1]];
const DIAG = [[-1, -1], [-1, 1], [1, -1], [1, 1]];
const ORTHO = [[-1, 0], [1, 0], [0, -1], [0, 1]];

// Is `s` attacked by side `byWhite` on board `sq`?
export function attacked(sq, s, byWhite) {
    const r = rankOf(s), f = fileOf(s);
    const sign = byWhite ? 1 : -1;
    // pawns: a white pawn attacks toward rank 8 (lower rank index)
    const pr = byWhite ? r + 1 : r - 1;
    for (const df of [-1, 1]) {
        if (onBoard(pr, f + df) && sq[pr * 8 + f + df] === sign * 1) return true;
    }
    for (const [dr, df] of KNIGHT) {
        if (onBoard(r + dr, f + df) && sq[(r + dr) * 8 + f + df] === sign * 2) return true;
    }
    for (const [dr, df] of KING) {
        if (onBoard(r + dr, f + df) && sq[(r + dr) * 8 + f + df] === sign * 6) return true;
    }
    for (const [dirs, a, b] of [[DIAG, 3, 5], [ORTHO, 4, 5]]) {
        for (const [dr, df] of dirs) {
            let rr = r + dr, ff = f + df;
            while (onBoard(rr, ff)) {
                const p = sq[rr * 8 + ff];
                if (p !== 0) {
                    if (p === sign * a || p === sign * b) return true;
                    break;
                }
                rr += dr; ff += df;
            }
        }
    }
    return false;
}

function pseudo(pos) {
    const { sq, white } = pos;
    const sign = white ? 1 : -1;
    const out = [];
    const add = (from, to, promo = 0, kind = "") => out.push({ from, to, promo, kind });
    for (let s = 0; s < 64; s++) {
        const p = sq[s] * sign;
        if (p <= 0) continue;
        const r = rankOf(s), f = fileOf(s);
        if (p === 1) {
            const dr = white ? -1 : 1;
            const lastRank = white ? 0 : 7;
            const startRank = white ? 6 : 1;
            const push = (to, kind) => {
                if (rankOf(to) === lastRank) {
                    for (const pr of [2, 3, 4, 5]) add(s, to, pr, kind);
                } else add(s, to, 0, kind);
            };
            if (onBoard(r + dr, f) && sq[(r + dr) * 8 + f] === 0) {
                push((r + dr) * 8 + f, "");
                if (r === startRank && sq[(r + 2 * dr) * 8 + f] === 0) add(s, (r + 2 * dr) * 8 + f, 0, "double");
            }
            for (const df of [-1, 1]) {
                if (!onBoard(r + dr, f + df)) continue;
                const to = (r + dr) * 8 + f + df;
                if (sq[to] * sign < 0) push(to, "");
                else if (to === pos.ep && sq[to] === 0) add(s, to, 0, "ep");
            }
        } else if (p === 2 || p === 6) {
            for (const [dr, df] of p === 2 ? KNIGHT : KING) {
                if (!onBoard(r + dr, f + df)) continue;
                const to = (r + dr) * 8 + f + df;
                if (sq[to] * sign <= 0) add(s, to);
            }
        } else {
            const dirs = p === 3 ? DIAG : p === 4 ? ORTHO : DIAG.concat(ORTHO);
            for (const [dr, df] of dirs) {
                let rr = r + dr, ff = f + df;
                while (onBoard(rr, ff)) {
                    const to = rr * 8 + ff;
                    if (sq[to] * sign > 0) break;
                    add(s, to);
                    if (sq[to] !== 0) break;
                    rr += dr; ff += df;
                }
            }
        }
    }
    // castling
    const c = pos.castle;
    const home = white ? 60 : 4;
    if (sq[home] === sign * 6 && !attacked(sq, home, !white)) {
        const ks = white ? "K" : "k", qs = white ? "Q" : "q";
        if (c.includes(ks) && sq[home + 3] === sign * 4 && sq[home + 1] === 0 && sq[home + 2] === 0 &&
            !attacked(sq, home + 1, !white) && !attacked(sq, home + 2, !white)) {
            add(home, home + 2, 0, "castle");
        }
        if (c.includes(qs) && sq[home - 4] === sign * 4 && sq[home - 1] === 0 && sq[home - 2] === 0 &&
            sq[home - 3] === 0 && !attacked(sq, home - 1, !white) && !attacked(sq, home - 2, !white)) {
            add(home, home - 2, 0, "castle");
        }
    }
    return out;
}

export function referenceLegalMoves(fen) {
    const pos = parseFen(fen);
    const sign = pos.white ? 1 : -1;
    const keys = [];
    for (const m of pseudo(pos)) {
        const b = pos.sq.slice();
        const piece = b[m.from];
        b[m.to] = m.promo ? sign * m.promo : piece;
        b[m.from] = 0;
        if (m.kind === "ep") b[m.to + (pos.white ? 8 : -8)] = 0;
        if (m.kind === "castle") {
            if (m.to > m.from) { b[m.from + 1] = b[m.from + 3]; b[m.from + 3] = 0; }
            else { b[m.from - 1] = b[m.from - 4]; b[m.from - 4] = 0; }
        }
        const king = b.indexOf(sign * 6);
        if (!attacked(b, king, !pos.white)) keys.push(`${m.from}-${m.to}-${m.promo}`);
    }
    return keys.sort();
}

// Colour-flip a FEN: mirror ranks, swap piece colours, side to move,
// castling rights and the en-passant rank.
export function flipFen(fen) {
    const [placement, stm, castling, ep, half = "0", full = "1"] = fen.trim().split(/\s+/);
    const swap = ch => (/[a-z]/.test(ch) ? ch.toUpperCase() : ch.toLowerCase());
    const rows = placement.split("/").reverse().map(row => [...row].map(swap).join(""));
    let cr = "-";
    if (castling !== "-") {
        const flipped = [...castling].map(swap).join("");
        cr = ["K", "Q", "k", "q"].filter(x => flipped.includes(x)).join("") || "-";
    }
    const e = ep === "-" ? "-" : ep[0] + (9 - Number(ep[1]));
    return [rows.join("/"), stm === "w" ? "b" : "w", cr, e, half, full].join(" ");
}
