// trappedrook step (2026-12-10): a rook boxed in on its king's wing, with the
// king on its first/second rank between rook and centre, is penalised (more
// once castling rights are gone). Motivating game: lichess rV9AUsLH, Coach as
// Black played ...Kd8 / ...Kc8 and the a8 rook never moved until 36...Ra7
// 37...Ra8. COACH_TRAPPED_ROOK=0 restores the old evaluation (env is read at
// load time, so the off case is checked through the exported flag).
import test from "node:test";
import assert from "node:assert/strict";

import Board from "../js/core/board.js";
import FEN from "../js/core/fen.js";
import Zobrist from "../js/engine/zobrist.js";
import Evaluation from "../js/engine/evaluation.js";
import { trappedRookScore, TRAPPED_ROOK_ON } from "../js/engine/trappedrook.js";

function load(fen) {
    const board = new Board();
    const zobrist = new Zobrist();
    zobrist.initialize();
    board.attachZobrist(zobrist);
    FEN.import(board, fen);
    return board;
}

function tr(fen) {
    const b = load(fen);
    return trappedRookScore(b, new Evaluation(b).gamePhase());
}

// Colour flip: mirror ranks, swap case, swap side to move and castling rights.
function flip(fen) {
    const [pos, stm, cas, ep] = fen.split(" ");
    const swap = s => s.replace(/[a-zA-Z]/g, c => c === c.toUpperCase() ? c.toLowerCase() : c.toUpperCase());
    const p = pos.split("/").reverse().map(swap).join("/");
    let c = cas === "-" ? "-" : swap(cas).split("").sort((a, b) => "KQkq".indexOf(a) - "KQkq".indexOf(b)).join("");
    const e = ep === "-" ? "-" : ep[0] + (9 - Number(ep[1]));
    return `${p} ${stm === "w" ? "b" : "w"} ${c} ${e} 0 1`;
}

// rV9AUsLH after 25...Nh3+ (Black king c8, a8 rook boxed in, no castling rights).
const RV_25 = "r1k1r3/1pp2p2/p1n1bB1p/8/8/2NBR1Pn/P1P2P1P/1R4K1 w - - 3 26";
// Same game after 36...Ra7 (the shuffle move).
const RV_36 = "2k5/rpp2rB1/p4P1p/4p3/4N2P/3P4/P3KP2/1R6 w - - 2 37";
// Rook free: rooks on d8/e7 (king c8, nothing boxed in).
const FREE = "2kr4/1pp1rp2/p1n1bB1p/8/8/2NBR1Pn/P1P2P1P/1R4K1 w - - 3 26";

test("trapped a8 rook behind the walked king is penalised (rV9AUsLH move 26)", { skip: !TRAPPED_ROOK_ON }, () => {
    const s = tr(RV_25);
    assert.ok(s > 0, `expected a penalty on Black (positive for White), got ${s}`);
});

test("penalty still on at the 36...Ra7 shuffle", { skip: !TRAPPED_ROOK_ON }, () => {
    assert.ok(tr(RV_36) > 0, `got ${tr(RV_36)}`);
});

test("no penalty when the rook is free", () => {
    assert.equal(tr(FREE), 0);
});

test("no penalty at the start position (castling still frees both rooks)", () => {
    assert.equal(tr("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"), 0);
});

test("castling right on the rook's wing exempts a king still on e1/e8", () => {
    // White king e1 with K right, h1 rook boxed by g1 knight / h2 pawn: exempt.
    assert.equal(tr("4k3/8/8/8/8/8/6PP/4K1NR w K - 0 1"), 0);
    // Same, rights gone: penalised (negative for White).
    assert.ok(tr("4k3/8/8/8/8/8/6PP/4K1NR w - - 0 1") < 0);
});

test("trapped-rook term is colour-flip symmetric", () => {
    for (const fen of [RV_25, RV_36, FREE,
        "4k3/8/8/8/8/8/6PP/4K1NR w - - 0 1",
        "r1bq1rk1/ppp2ppp/2n2n2/3pp3/8/5NP1/PPPPPPBP/RNBQ1KR1 b - - 0 1",
        "rn3k1r/ppp2pp1/8/8/8/8/PPP2PPP/R3K2R w KQ - 0 1"]) {
        assert.equal(tr(fen) + tr(flip(fen)), 0, fen);
    }
});

test("COACH_TRAPPED_ROOK=0 turns the term off (zero)", async () => {
    const { execFileSync } = await import("node:child_process");
    const { fileURLToPath } = await import("node:url");
    const mod = new URL("../js/engine/trappedrook.js", import.meta.url).href;
    const board = new URL("../js/core/board.js", import.meta.url).href;
    const fenm = new URL("../js/core/fen.js", import.meta.url).href;
    const zob = new URL("../js/engine/zobrist.js", import.meta.url).href;
    const code = `
        const { trappedRookScore, TRAPPED_ROOK_ON } = await import(${JSON.stringify(mod)});
        const Board = (await import(${JSON.stringify(board)})).default;
        const FEN = (await import(${JSON.stringify(fenm)})).default;
        const Zobrist = (await import(${JSON.stringify(zob)})).default;
        const b = new Board(); const z = new Zobrist(); z.initialize(); b.attachZobrist(z);
        FEN.import(b, ${JSON.stringify(RV_25)});
        console.log(String(TRAPPED_ROOK_ON) + " " + trappedRookScore(b, 24));`;
    const out = execFileSync(process.execPath, ["--input-type=module", "-e", code], {
        env: { ...process.env, COACH_TRAPPED_ROOK: "0" },
        cwd: fileURLToPath(new URL("..", import.meta.url)),
        encoding: "utf8"
    }).trim();
    assert.equal(out, "false 0");
});

// Codex review 2 (2026-12-14): castling exempts only the corner rook it moves.
const KS_SECOND = "4k3/8/8/8/8/7P/6NR/4K2R w K - 0 20";   // h2 rook boxed, O-O moves h1 not h2
const KS_CORNER = "4k3/8/8/8/8/8/6PP/4K2R w K - 0 1";     // only the h1 rook: castling frees it
const QS_CORNER = "4k3/8/8/8/8/8/PP6/R3K3 w Q - 0 1";      // only the a1 rook: castling frees it

// (Queenside has no second-rook case: with the king on e1/e8 the term only
// looks at rooks on the king's side of the e-file, f-h; a king already on
// a-d is not at home, so castling rights never exempt anything there.)
for (const [label, fen] of [["kingside", KS_SECOND]]) {
    test(`second ${label} rook is not exempted by castling rights (both colours)`, { skip: !TRAPPED_ROOK_ON }, () => {
        const w = tr(fen), b = tr(flip(fen));
        assert.ok(w < 0, `White's boxed second rook should be penalised, got ${w}`);
        assert.equal(b, -w, "colour flip must mirror the score");
        // Codex's numbers: -19 before O-O, -38 after it (h2 never moved).
        assert.equal(w, -19);
        assert.equal(tr("4k3/8/8/8/8/7P/6NR/5RK1 b - - 1 20"), -38);
    });
}

for (const [label, fen] of [["kingside", KS_CORNER], ["queenside", QS_CORNER]]) {
    test(`corner ${label} rook with castling rights stays exempt (both colours)`, () => {
        assert.equal(tr(fen), 0);
        assert.equal(tr(flip(fen)), 0);
    });
}
