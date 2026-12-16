// Export released Coach2 v2.0.0 fixed-depth search observations for the
// isolated Rust coach2-search port. Reference data only: this script reads
// the frozen Coach2 checkout and writes JSONL, it never builds or runs Rust.
//
// Usage: node scripts/coach2_search_reference.mjs <coach2-root> <jobs.tsv> <out.jsonl>
// Jobs: id<TAB>fen|startpos<TAB>space-separated UCI moves<TAB>depth
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {readFileSync, writeFileSync, mkdirSync} from "node:fs";
import {dirname, join, resolve} from "node:path";
import {pathToFileURL} from "node:url";
import {SOURCE, cleanEnvironment} from "./coach2_reference.mjs";

export const MAX_DEPTH = 10;

export function parseJobs(text) {
  const jobs = [];
  const seen = new Set();
  for (const [index, line] of text.split("\n").entries()) {
    if (!line.trim()) continue;
    const parts = line.replace(/\r$/, "").split("\t");
    assert.equal(parts.length, 4, `job line ${index + 1} needs 4 tab-separated fields`);
    const [id, fen, moves, depthText] = parts;
    assert.match(id, /^[A-Za-z0-9_.-]{1,64}$/, `bad job id on line ${index + 1}`);
    assert.ok(!seen.has(id), `duplicate job id ${id}`);
    seen.add(id);
    assert.ok(fen === "startpos" || fen.split(" ").length === 6, `bad FEN for ${id}`);
    const list = moves.split(" ").filter(Boolean);
    for (const mv of list) assert.match(mv, /^[a-h][1-8][a-h][1-8][nbrq]?$/, `bad move ${mv} in ${id}`);
    assert.match(depthText, /^[1-9][0-9]?$/, `bad depth for ${id}`);
    const depth = Number(depthText);
    assert.ok(depth >= 1 && depth <= MAX_DEPTH, `depth out of range for ${id}`);
    jobs.push({id, fen, moves: list, depth});
  }
  assert.ok(jobs.length > 0, "no jobs");
  return jobs;
}

const square = s => "abcdefgh"[s & 7] + (8 - (s >> 3));
export function toUci(m) {
  let text = square(m.fromSquare) + square(m.toSquare);
  if (m.isPromotion()) text += "  nbrq"[Math.abs(m.promotedPiece)].trim();
  return text;
}

export async function run(root, jobs) {
  cleanEnvironment(process.env);
  const head = execFileSync("git", ["rev-parse", "HEAD"], {cwd: root, encoding: "utf8"}).trim();
  assert.equal(head, SOURCE, "Coach2 reference must be the frozen released source");
  const uci = await import(pathToFileURL(join(root, "js/uci/uciengine.js")).href);
  const out = [];
  const log = console.log;
  const table = console.table;
  for (const job of jobs) {
    const engine = uci.createEngineCore(job.fen === "startpos" ? null : job.fen);
    for (const mv of job.moves) uci.applyUciMove(engine, mv);
    let r;
    console.log = () => {};
    console.table = () => {};
    try {
      r = engine.search.bestMove(job.depth, {quiet: true});
    } finally {
      console.log = log;
      console.table = table;
    }
    const s = engine.search;
    out.push({
      id: job.id,
      best: r.move ? toUci(r.move) : null,
      score: s.lastSearchScore,
      depth: r.completedDepth,
      nodes: r.nodes,
      leafNodes: r.leafNodes,
      cutoffs: r.cutoffs,
      pv: (r.pv || []).map(toUci),
      root: (r.rootMoves || []).map(x => [toUci(x.move), x.score, x.bound ?? null]),
      stop: r.stopReason,
      stats: {
        nullCutoffs: s.nullCutoffs,
        lmr: s.lmrReductions,
        see: s.seePrunes,
        lmp: s.lateMovePrunes,
        rfp: s.reverseFutilityCutoffs,
        se: s.singularTests ?? 0,
        qtt: s.qttHits,
        asp: s.aspirationResearches,
      },
    });
  }
  return out;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [root, jobsPath, outPath] = process.argv.slice(2);
  assert.ok(root && jobsPath && outPath, "usage: coach2_search_reference.mjs <coach2-root> <jobs.tsv> <out.jsonl>");
  const rows = await run(resolve(root), parseJobs(readFileSync(jobsPath, "utf8")));
  mkdirSync(dirname(resolve(outPath)), {recursive: true});
  writeFileSync(outPath, rows.map(r => JSON.stringify(r)).join("\n") + "\n");
  log(`exported ${rows.length} Coach2 search observations`);
}
function log(text) { process.stdout.write(text + "\n"); }
