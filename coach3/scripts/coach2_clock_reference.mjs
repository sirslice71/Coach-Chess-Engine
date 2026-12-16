// Export released Coach2 v2.0.0 clock-policy observations for the isolated
// Rust coach2-search clock port. The released UciSession handles each
// "position" and "go" command; its search call is replaced by a recorder so
// no search runs and the exact budget, soft limit, plateau gate and
// depth-1 shortcuts it would use are captured.
//
// Usage: node scripts/coach2_clock_reference.mjs <coach2-root> <clock-jobs.tsv> <out.jsonl>
// Jobs: session<TAB>id<TAB>fen|startpos<TAB>uci moves<TAB>go tokens
// Consecutive rows with the same session share one UciSession.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {readFileSync, writeFileSync, mkdirSync} from "node:fs";
import {dirname, join, resolve} from "node:path";
import {pathToFileURL} from "node:url";
import {SOURCE, cleanEnvironment} from "./coach2_reference.mjs";

const ID = /^[A-Za-z0-9_.-]{1,64}$/;

export function parseClockJobs(text) {
  const jobs = [];
  const seen = new Set();
  for (const [index, line] of text.split("\n").entries()) {
    if (!line.trim()) continue;
    const parts = line.replace(/\r$/, "").split("\t");
    assert.equal(parts.length, 5, `clock job line ${index + 1} needs 5 tab-separated fields`);
    const [session, id, fen, moves, go] = parts;
    assert.match(session, ID, `bad session on line ${index + 1}`);
    assert.match(id, ID, `bad id on line ${index + 1}`);
    assert.ok(!seen.has(id), `duplicate id ${id}`);
    seen.add(id);
    assert.ok(fen === "startpos" || fen.split(" ").length === 6, `bad FEN for ${id}`);
    const list = moves.split(" ").filter(Boolean);
    for (const mv of list) assert.match(mv, /^[a-h][1-8][a-h][1-8][nbrq]?$/, `bad move ${mv} in ${id}`);
    const tokens = go.split(/\s+/).filter(Boolean);
    assert.equal(tokens[0], "go", `go tokens for ${id} must start with go`);
    assert.ok(tokens.every(t => /^[A-Za-z0-9+.-]{1,24}$/.test(t)), `bad go token in ${id}`);
    jobs.push({session, id, fen, moves: list, go: tokens.join(" ")});
  }
  assert.ok(jobs.length > 0, "no clock jobs");
  return jobs;
}

export async function run(root, jobs) {
  cleanEnvironment(process.env);
  const head = execFileSync("git", ["rev-parse", "HEAD"], {cwd: root, encoding: "utf8"}).trim();
  assert.equal(head, SOURCE, "Coach2 reference must be the frozen released source");
  const uci = await import(pathToFileURL(join(root, "js/uci/uciengine.js")).href);
  const rows = [];
  let current = null;
  let session = null;
  for (const job of jobs) {
    if (job.session !== current) {
      current = job.session;
      session = new uci.UciSession();
      // Opening variety picks random book moves before any time management.
      assert.deepEqual(session.handleCommand("setoption name OpeningVariety value false"), []);
    }
    const position = job.fen === "startpos" ? ["position", "startpos"] : ["position", "fen", job.fen];
    if (job.moves.length) position.push("moves", ...job.moves);
    session.handleCommand(position.join(" "));
    const engine = session.engine;
    const legal = engine.legalMoveGenerator.generateMoves();
    const calls = [];
    engine.search.bestMove = (depth, options) => {
      calls.push({depth, options: {...options}, timing: session.lastTiming ? {...session.lastTiming} : null});
      return {move: legal[0], depth: 1, nodes: 0, pv: [legal[0]]};
    };
    const output = session.handleCommand(job.go);
    const tokens = job.go.split(" ");
    const whiteToMove = engine.board.sideToMove > 0;
    const ownIndex = tokens.indexOf(whiteToMove ? "wtime" : "btime");
    const ownTime = ownIndex !== -1 && ownIndex < tokens.length - 1 ? Number.parseInt(tokens[ownIndex + 1], 10) || 0 : 0;
    const facts = {
      fullmove: session.currentFullMoveNumber,
      material: engine.board.whiteMaterial + engine.board.blackMaterial,
      inCheck: engine.board.isInCheck(),
      legal: legal.length,
      captures: legal.filter(m => m.isCapture()).length,
    };
    const row = {id: job.id, plan: null, depth: null, alloc: null, hard: null, soft: null, gateMin: null,
      gateMinStop: null, mateInOne: false};
    assert.ok(calls.length <= 1, `${job.id}: more than one search call`);
    if (calls.length === 0) {
      row.plan = output.some(l => l.startsWith("info string")) ? "unsupported" : "none";
      assert.ok(output.at(-1) === "bestmove 0000", `${job.id}: expected no move`);
    } else {
      const {depth, options, timing} = calls[0];
      row.depth = depth;
      if (options.deadlineMs === undefined) {
        if (timing && timing.mode === "clock") {
          row.plan = "depth1";
          row.mateInOne = timing.stop === "mate-in-1";
          assert.equal(depth, 1);
        } else {
          row.plan = "depth";
        }
      } else if (timing.mode === "clock") {
        row.plan = "clock";
        row.alloc = timing.alloc;
        row.hard = options.deadlineMs - timing.start;
        row.soft = timing.soft;
        assert.ok(Math.abs(options.softDeadlineMs - timing.start - timing.soft) < 1e-6, `${job.id}: soft deadline`);
        assert.equal(options.rootPlateauEarlyStop, true);
        assert.equal(options.mateStop, true);
        row.gateMin = timing.gateMin;
        row.gateMinStop = options.plateauGate ? options.plateauGate.minStopMs - timing.start : null;
        if (options.plateauGate) assert.equal(options.plateauGate.scoreBandCp, 20);
        assert.equal(timing.gate, options.plateauGate !== null);
      } else {
        assert.equal(timing.mode, "movetime");
        row.plan = "movetime";
        row.alloc = timing.alloc;
        row.hard = options.deadlineMs - timing.start;
      }
    }
    Object.assign(row, facts, {
      multiplier: uci.complexityMultiplier({inCheck: facts.inCheck, legalMoveCount: facts.legal,
        captureCount: facts.captures, totalMaterial: facts.material, fullMoveNumber: facts.fullmove,
        remainingTime: ownTime}),
      startClock: session.gameStartClockMs,
    });
    rows.push(row);
  }
  return rows;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [root, jobsPath, outPath] = process.argv.slice(2);
  assert.ok(root && jobsPath && outPath, "usage: coach2_clock_reference.mjs <coach2-root> <clock-jobs.tsv> <out.jsonl>");
  const rows = await run(resolve(root), parseClockJobs(readFileSync(jobsPath, "utf8")));
  mkdirSync(dirname(resolve(outPath)), {recursive: true});
  writeFileSync(outPath, rows.map(r => JSON.stringify(r)).join("\n") + "\n");
  process.stdout.write(`exported ${rows.length} Coach2 clock observations\n`);
}
