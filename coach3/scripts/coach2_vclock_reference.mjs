// Export released Coach2 v2.0.0 `go` answers on a virtual clock for the
// opt-in Rust coach2-search-lab --vclock mode.
//
// For each job a fresh released UciSession gets OpeningVariety off,
// Telemetry on and the job's Hash size, then the position and the `go`.
// While it runs, performance.now() returns base + search.nodes * msPerNode,
// so every deadline poll, soft check, stability rescale and plateau-gate
// test is a function of the node count. performance.now() is restored after
// the export.
//
// Usage: node scripts/coach2_vclock_reference.mjs <coach2-root> <jobs.tsv> <out.jsonl>
// Jobs: id<TAB>fen<TAB>uci moves<TAB>go tokens<TAB>ms per node<TAB>clock base ms<TAB>hash MB
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {readFileSync, writeFileSync, mkdirSync} from "node:fs";
import {dirname, join, resolve} from "node:path";
import {pathToFileURL} from "node:url";
import {SOURCE, cleanEnvironment} from "./coach2_reference.mjs";

const ID = /^[A-Za-z0-9_.-]{1,64}$/;
const FIELD = /^[A-Za-z0-9 /+.-]{0,400}$/;
const NUMBER = /^[0-9]+(\.[0-9]+)?(e-?[0-9]+)?$/;

export function parseVclockJobs(text) {
  const jobs = [];
  const seen = new Set();
  for (const [index, raw] of text.split("\n").entries()) {
    const line = raw.replace(/\r$/, "");
    if (!line.trim()) continue;
    const parts = line.split("\t");
    assert.equal(parts.length, 7, `vclock job line ${index + 1} needs 7 tab-separated fields`);
    const [id, fen, moves, go, msPerNode, baseMs, hashMB] = parts;
    assert.match(id, ID, `bad id on line ${index + 1}`);
    assert.ok(!seen.has(id), `duplicate id ${id}`);
    seen.add(id);
    for (const field of [fen, moves, go]) assert.match(field, FIELD, `bad characters in ${id}`);
    for (const field of [msPerNode, baseMs, hashMB]) assert.match(field, NUMBER, `bad number in ${id}`);
    assert.ok(Number(msPerNode) > 0, `${id}: ms per node must be positive`);
    jobs.push({id, fen, moves, go, msPerNode: Number(msPerNode), baseMs: Number(baseMs), hashMB: Number(hashMB)});
  }
  assert.ok(jobs.length > 0, "no vclock jobs");
  return jobs;
}

export async function run(root, jobs) {
  cleanEnvironment(process.env);
  const head = execFileSync("git", ["rev-parse", "HEAD"], {cwd: root, encoding: "utf8"}).trim();
  assert.equal(head, SOURCE, "Coach2 reference must be the frozen released source");
  const uci = await import(pathToFileURL(join(root, "js/uci/uciengine.js")).href);
  const realNow = performance.now;
  let session = null;
  let clock = {base: 0, k: 0};
  performance.now = () => clock.base + (session?.engine?.search?.nodes ?? 0) * clock.k;
  const out = [];
  try {
    for (const job of jobs) {
      clock = {base: 0, k: 0};
      session = new uci.UciSession();
      const position = job.moves.trim()
        ? `position fen ${job.fen} moves ${job.moves}`
        : `position fen ${job.fen}`;
      for (const command of [
        "uci",
        "setoption name OpeningVariety value false",
        "setoption name Telemetry value true",
        `setoption name Hash value ${job.hashMB}`,
        "isready",
        "ucinewgame",
        position
      ]) {
        const lines = session.handleCommand(command);
        assert.ok(!lines.some(l => l.startsWith("bestmove")), `${job.id}: setup refused`);
      }
      clock = {base: job.baseMs, k: job.msPerNode};
      const lines = session.handleCommand(`go ${job.go}`);
      const search = session.engine.search;
      out.push({
        id: job.id,
        lines,
        nodes: search.nodes,
        partialAdoptions: search.partialAdoptions ?? 0,
        stabilityFactor: search.stabilityFactor ?? null
      });
      session = null;
    }
  } finally {
    performance.now = realNow;
  }
  return out;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [root, jobsPath, outPath] = process.argv.slice(2);
  assert.ok(root && jobsPath && outPath, "usage: coach2_vclock_reference.mjs <coach2-root> <jobs.tsv> <out.jsonl>");
  const jobs = parseVclockJobs(readFileSync(jobsPath, "utf8"));
  mkdirSync(dirname(resolve(outPath)), {recursive: true});
  const records = await run(resolve(root), jobs);
  writeFileSync(outPath, records.map(r => JSON.stringify(r)).join("\n") + "\n");
  console.log(`exported ${records.length} Coach2 virtual-clock answers`);
}
