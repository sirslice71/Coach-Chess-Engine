// stopperfix (2026-12-10): a passed pawn's stopper-quality penalty is capped at
// the passer's own worth (passed bonus + promotion danger). Codex evalsym
// review fixture: recognising Black's b4/f4 passers (rank-comparison fix)
// used to add ~+352cp of stopper penalty against them (stopper term 212,
// whole eval +264 for White in a position Stockfish calls level).
// COACH_STOPPER_CAP=0 restores the old penalty (env is read at load time,
// so the off case is not exercised here).
import test from "node:test";
import assert from "node:assert/strict";

import Board from "../js/core/board.js";
import FEN from "../js/core/fen.js";
import Zobrist from "../js/engine/zobrist.js";
import Evaluation from "../js/engine/evaluation.js";

const capOn = process.env.COACH_STOPPER_CAP !== "0";

function evalFen(fen) {
    const board = new Board();
    const zobrist = new Zobrist();
    zobrist.initialize();
    board.attachZobrist(zobrist);
    FEN.import(board, fen);
    return new Evaluation(board).evaluate();
}

const PASSERS = "3rr1k1/1bn2p2/1p4pp/2qP4/PpPNPpP1/1R3R1P/5Q2/1B4K1 b - - 1 53";
const PASSERS_FLIP = "1b4k1/5q2/1r3r1p/pPpnpPp1/2Qp4/1P4PP/1BN2P2/3RR1K1 w - - 1 53";

test("blockaded passers: stopper penalty no larger than the passers' worth", { skip: !capOn }, () => {
    const r = evalFen(PASSERS);
    const p = r.pawns;
    // Old uncapped value was +212 (penalty on Black's passers).
    assert.ok(Math.abs(p.stopperQuality) <= 60, `stopperQuality ${p.stopperQuality}`);
    assert.ok(Math.abs(r.total) <= 120, `total ${r.total}`);
});

test("stopper cap is colour-flip symmetric", () => {
    const a = evalFen(PASSERS), b = evalFen(PASSERS_FLIP);
    assert.equal(a.pawns.stopperQuality + b.pawns.stopperQuality, 0);
    // Coach 2.0.0: the stopper term itself is exactly symmetric (above).
    // The whole-eval total carries a pre-existing 1 cp taper-rounding bias
    // (present on the bases before stopperfix: 18d1fc2, 8cbcee7, 52554ab
    // all sum to 1 on this pair); evalsym_round_rt is the queued fix.
    assert.ok(Math.abs(a.total + b.total) <= 1, `total asymmetry ${a.total + b.total}`);
});

// Codex review 2 (2026-12-14, P3): COACH_STOPPER_CAP_FRACTION parsing. The
// fraction is read at module load, so each case runs in a fresh process.
test("stopper cap fraction: explicit 0 is honoured, negative falls back to default", async () => {
    const { execFileSync } = await import("node:child_process");
    const { fileURLToPath } = await import("node:url");
    const root = fileURLToPath(new URL("..", import.meta.url));
    const probe = `
        const Board = (await import("./js/core/board.js")).default;
        const FEN = (await import("./js/core/fen.js")).default;
        const Zobrist = (await import("./js/engine/zobrist.js")).default;
        const Evaluation = (await import("./js/engine/evaluation.js")).default;
        const b = new Board(); const z = new Zobrist(); z.initialize(); b.attachZobrist(z);
        FEN.import(b, "8/8/3r4/3P4/8/8/8/4K2k w - - 0 1");
        console.log(new Evaluation(b).evaluateStopperQuality(27, true));`;
    const run = env => Number(execFileSync(process.execPath, ["--input-type=module", "-e", probe],
        { cwd: root, env: { ...process.env, ...env }, encoding: "utf8" }).trim().split("\n").pop());
    const def = run({ COACH_STOPPER_CAP_FRACTION: "" });
    assert.ok(def < 0, `default stopper penalty should be negative, got ${def}`);
    assert.equal(run({ COACH_STOPPER_CAP_FRACTION: "0" }) + 0, 0, "fraction 0 must zero the capped penalty");
    assert.equal(run({ COACH_STOPPER_CAP_FRACTION: "-1" }), def, "negative fraction must fall back to the default");
    assert.equal(run({ COACH_STOPPER_CAP_FRACTION: "abc" }), def, "invalid fraction must fall back to the default");
});
