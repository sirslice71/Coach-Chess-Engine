import test from "node:test";
import assert from "node:assert/strict";

import {
    DEFAULT_OPENING_WEIGHTS,
    UciSession,
    caroKannD5IsSafe,
    isStandardStartFen,
    parseOpeningWeights,
    pickWeightedOpening
} from "../js/uci/uciengine.js";

const START_FEN =
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

const CLOCK_GO =
    "go wtime 180000 btime 180000 winc 1000 binc 1000";

function mulberry32(seed) {
    let a = seed >>> 0;
    return () => {
        a = (a + 0x6D2B79F5) >>> 0;
        let t = a;
        t = Math.imul(t ^ (t >>> 15), t | 1);
        t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}

function session({ enabled = true, rng = null } = {}) {
    const s = new UciSession();
    s.openingVarietyEnabled = enabled;
    if (rng) {
        s.openingRng = rng;
    }
    return s;
}

function bestMove(lines) {
    const line = lines.find(l => l.startsWith("bestmove "));
    return line ? line.slice("bestmove ".length) : null;
}

function isVariety(lines) {
    return lines.includes("info string OpeningVariety move (no search)");
}

function countingRng(value = 0.1) {
    const rng = () => {
        rng.calls++;
        return value;
    };
    rng.calls = 0;
    return rng;
}

const TABLE = parseOpeningWeights(DEFAULT_OPENING_WEIGHTS).table;

const EXPECTED = {
    start: { e2e4: 30, d2d4: 30, c2c4: 20, g1f3: 20 },
    e2e4: { c7c6: 50, e7e5: 25, c7c5: 25 },
    d2d4: { d7d5: 50, g8f6: 50 },
    c2c4: { g8f6: 40, e7e5: 30, c7c5: 30 },
    g1f3: { d7d5: 50, g8f6: 50 }
};

function rowFor(key) {
    return key === "start" ? TABLE.start : TABLE.replies.get(key);
}

test("default table parses to Craig's percentages", () => {
    for (const [key, want] of Object.entries(EXPECTED)) {
        const got = Object.fromEntries(rowFor(key).map(e => [e.uci, e.weight]));
        assert.deepEqual(got, want, key);
    }
    assert.equal(TABLE.replies.size, 4);
});

test("100k draws per row match the table within 0.6 percentage points", () => {
    for (const rng of [mulberry32(12345), Math.random]) {
        for (const [key, want] of Object.entries(EXPECTED)) {
            const row = rowFor(key);
            const counts = {};
            const n = 100000;
            for (let i = 0; i < n; i++) {
                const m = pickWeightedOpening(row, rng);
                counts[m] = (counts[m] || 0) + 1;
            }
            for (const [move, pct] of Object.entries(want)) {
                const got = (100 * (counts[move] || 0)) / n;
                assert.ok(Math.abs(got - pct) < 0.6, `${key} ${move}: ${got.toFixed(2)}% vs ${pct}%`);
            }
        }
    }
});

test("pickWeightedOpening boundaries and zero weights", () => {
    const row = rowFor("start");
    assert.equal(pickWeightedOpening(row, () => 0), "e2e4");
    assert.equal(pickWeightedOpening(row, () => 0.2999), "e2e4");
    assert.equal(pickWeightedOpening(row, () => 0.3), "d2d4");
    assert.equal(pickWeightedOpening(row, () => 0.6), "c2c4");
    assert.equal(pickWeightedOpening(row, () => 0.8), "g1f3");
    assert.equal(pickWeightedOpening(row, () => 0.999999), "g1f3");
    const zeroed = parseOpeningWeights("start: e4 0, d4 5").table.start;
    for (const r of [0, 0.5, 0.9999]) {
        assert.equal(pickWeightedOpening(zeroed, () => r), "d2d4");
    }
});

test("White start move plays instantly with an info string", () => {
    for (const [roll, expected] of [[0.1, "e2e4"], [0.4, "d2d4"], [0.7, "c2c4"], [0.9, "g1f3"]]) {
        const s = session({ rng: () => roll });
        s.handleCommand("position startpos");
        const t0 = Date.now();
        const lines = s.handleCommand(CLOCK_GO);
        assert.ok(Date.now() - t0 < 500, "should not search");
        assert.equal(bestMove(lines), expected);
        assert.ok(isVariety(lines));
        assert.ok(lines.includes(`info depth 1 score cp 0 nodes 1 pv ${expected}`), lines.join(" | "));
    }
});

test("Black replies follow each first-move row", () => {
    const cases = [
        ["e2e4", 0.1, "c7c6"], ["e2e4", 0.6, "e7e5"], ["e2e4", 0.9, "c7c5"],
        ["d2d4", 0.2, "d7d5"], ["d2d4", 0.7, "g8f6"],
        ["c2c4", 0.2, "g8f6"], ["c2c4", 0.5, "e7e5"], ["c2c4", 0.9, "c7c5"],
        ["g1f3", 0.2, "d7d5"], ["g1f3", 0.7, "g8f6"]
    ];
    for (const [first, roll, expected] of cases) {
        const s = session({ rng: () => roll });
        s.handleCommand(`position startpos moves ${first}`);
        const lines = s.handleCommand("go movetime 1000");
        assert.equal(bestMove(lines), expected, `${first} @${roll}`);
        assert.ok(isVariety(lines));
    }
    // start FEN + moves counts as the same game
    const s = session({ rng: () => 0.1 });
    s.handleCommand(`position fen ${START_FEN} moves e2e4`);
    assert.equal(bestMove(s.handleCommand(CLOCK_GO)), "c7c6");
});

test("Caro-Kann: 2...d5 after 1.e4 c6 and a normal White 2nd move", () => {
    for (const second of ["d2d4", "g1f3", "b1c3", "c2c4", "f1c4", "d1f3", "d1h5", "e4e5", "a2a3"]) {
        const rng = countingRng();
        const s = session({ rng });
        s.handleCommand(`position startpos moves e2e4 c7c6 ${second}`);
        const lines = s.handleCommand(CLOCK_GO);
        assert.equal(bestMove(lines), "d7d5", second);
        assert.ok(isVariety(lines), second);
        assert.equal(rng.calls, 0, "d5 is not random");
    }
});

test("Caro-Kann guard: d5 illegal, in check, or losing material -> false", () => {
    // safe
    assert.equal(caroKannD5IsSafe(["e2e4", "c7c6", "d2d4"]), true);
    // d5 loses a pawn: d5 hit by e4+c4, defended only by the queen
    assert.equal(caroKannD5IsSafe(["e2e4", "c7c6", "c2c4", "c6c5", "a2a3"]), false);
    // d-pawn already moved: d7d5 illegal
    assert.equal(caroKannD5IsSafe(["e2e4", "c7c6", "d2d4", "d7d6", "g1f3"]), false);
    // in check
    assert.equal(caroKannD5IsSafe(["e2e4", "e7e5", "d1h5", "b8c6", "h5e5"]), false);
});

test("Caro follow-up toggle and line gating", () => {
    let rng = countingRng();
    let s = session({ rng });
    s.handleCommand("setoption name OpeningCaroD5 value false");
    s.handleCommand("position startpos moves e2e4 c7c6 d2d4");
    assert.ok(!isVariety(s.handleCommand("go movetime 50")));

    for (const pos of [
        "position startpos moves e2e4 e7e5 g1f3",
        "position startpos moves d2d4 c7c6 e2e4",
        "position fen rnbqkbnr/pp1ppppp/2p5/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2"
    ]) {
        rng = countingRng();
        s = session({ rng });
        s.handleCommand(pos);
        assert.ok(!isVariety(s.handleCommand("go movetime 50")), pos);
        assert.equal(rng.calls, 0, pos);
    }
});

test("never fires off-script: other first moves, transposed FENs, later moves, go depth", () => {
    const cases = [
        "position startpos moves b2b3",
        "position startpos moves e2e3",
        "position startpos moves g1f3 g8f6 f3g1 f6g8",
        "position startpos moves e2e4 e7e5",
        "position fen rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
        "position fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1",
        "position fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w Kkq - 0 1",
        "position fen 6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1"
    ];
    for (const pos of cases) {
        const rng = countingRng();
        const s = session({ rng });
        s.handleCommand(pos);
        const lines = s.handleCommand("go movetime 50");
        assert.equal(rng.calls, 0, pos);
        assert.ok(!isVariety(lines), pos);
        assert.ok(bestMove(lines));
    }

    // fresh session with no position command
    const rng = countingRng();
    const fresh = session({ rng });
    assert.ok(!isVariety(fresh.handleCommand("go movetime 50")));

    for (const pos of ["position startpos", "position startpos moves e2e4", "position startpos moves e2e4 c7c6 d2d4"]) {
        const r = countingRng();
        const s = session({ rng: r });
        s.handleCommand(pos);
        const lines = s.handleCommand("go depth 2");
        assert.ok(!isVariety(lines), `go depth must search: ${pos}`);
        assert.equal(r.calls, 0);
    }
});

test("go depth output is identical with the toggle on or off", () => {
    for (const pos of ["position startpos", "position startpos moves e2e4"]) {
        const on = session({ enabled: true, rng: countingRng() });
        const off = session({ enabled: false });
        on.handleCommand(pos);
        off.handleCommand(pos);
        assert.deepEqual(on.handleCommand("go depth 3"), off.handleCommand("go depth 3"), pos);
    }
});

test("OpeningVariety false restores the normal search everywhere", () => {
    for (const pos of ["position startpos", "position startpos moves e2e4", "position startpos moves e2e4 c7c6 d2d4"]) {
        const rng = countingRng();
        const s = session({ rng });
        s.handleCommand("setoption name OpeningVariety value false");
        s.handleCommand(pos);
        const lines = s.handleCommand("go movetime 100");
        assert.equal(rng.calls, 0, pos);
        assert.ok(!isVariety(lines), pos);
    }
    const s = session();
    s.handleCommand("setoption name OpeningVariety value false");
    assert.equal(s.openingVarietyEnabled, false);
    s.handleCommand("setoption name OpeningVariety value true");
    assert.equal(s.openingVarietyEnabled, true);
    s.handleCommand("setoption name OpeningVariety value maybe");
    assert.equal(s.openingVarietyEnabled, true, "invalid values ignored");
});

test("OpeningWeights option replaces the table; bad strings are rejected", () => {
    const s = session({ rng: () => 0.99 });
    assert.deepEqual(
        s.handleCommand("setoption name OpeningWeights value start: d4 1; d4: Nf6 1, e6 0"),
        []
    );
    s.handleCommand("position startpos");
    assert.equal(bestMove(s.handleCommand(CLOCK_GO)), "d2d4");
    s.handleCommand("position startpos moves d2d4");
    assert.equal(bestMove(s.handleCommand(CLOCK_GO)), "g8f6");
    s.handleCommand("position startpos moves e2e4");
    assert.ok(!isVariety(s.handleCommand("go movetime 50")), "row removed -> search");

    for (const bad of [
        "start: e5 50",
        "start e4 50",
        "start: e4",
        "start: e4 -5",
        "start: e4 0",
        "e4: d4 10",
        "Qh5: e5 10",
        ""
    ]) {
        const out = s.handleCommand(`setoption name OpeningWeights value ${bad}`);
        assert.ok(out.length === 1 && out[0].startsWith("info string OpeningWeights rejected"), `${bad} -> ${out}`);
    }
    // previous good table kept
    s.handleCommand("position startpos");
    assert.equal(bestMove(s.handleCommand(CLOCK_GO)), "d2d4");

    // UCI-coordinate tokens also work
    assert.ok(parseOpeningWeights("start: g1f3 1; g1f3: g8f6 1").table);
});

test("uci advertises the three options before uciok", () => {
    const lines = new UciSession().handleCommand("uci");
    const ok = lines.indexOf("uciok");
    const at = re => lines.findIndex(l => re.test(l));
    assert.ok(at(/^option name OpeningVariety type check default (true|false)$/) > -1);
    assert.ok(at(/^option name OpeningCaroD5 type check default true$/) > -1);
    assert.equal(
        lines[at(/^option name OpeningWeights /)],
        `option name OpeningWeights type string default ${DEFAULT_OPENING_WEIGHTS}`
    );
    assert.equal(ok, lines.length - 1);
});

test("isStandardStartFen ignores move counters only", () => {
    assert.equal(isStandardStartFen(START_FEN), true);
    assert.equal(isStandardStartFen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 5 9"), true);
    assert.equal(isStandardStartFen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1"), false);
    assert.equal(isStandardStartFen(null), false);
});
