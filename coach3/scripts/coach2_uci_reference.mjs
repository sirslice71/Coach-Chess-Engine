// Export released Coach2 v2.0.0 UCI responses for the opt-in Rust
// coach2-uci front end. Each script line is one UCI command sent to the
// released UciSession, wrapped exactly like the released uci.js stdin loop
// (a thrown error answers "info string <message>" and "bestmove 0000").
//
// Usage: node scripts/coach2_uci_reference.mjs <coach2-root> <uci-script.tsv> <out.jsonl>
// Script: session<TAB>id<TAB>mode<TAB>command, mode exact|shape|options.
// Consecutive rows with the same session share one UciSession, which first
// gets "setoption name OpeningVariety value false" (not ported to Rust).
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {readFileSync, writeFileSync, mkdirSync} from "node:fs";
import {dirname, join, resolve} from "node:path";
import {pathToFileURL} from "node:url";
import {SOURCE, cleanEnvironment} from "./coach2_reference.mjs";

const ID = /^[A-Za-z0-9_.-]{1,64}$/;
const MODES = new Set(["exact", "shape", "options"]);

export function parseUciScript(text) {
  const rows = [];
  const seen = new Set();
  for (const [index, raw] of text.split("\n").entries()) {
    const line = raw.replace(/\r$/, "");
    if (!line.trim()) continue;
    const parts = line.split("\t");
    assert.equal(parts.length, 4, `uci script line ${index + 1} needs 4 tab-separated fields`);
    const [session, id, mode, command] = parts;
    assert.match(session, ID, `bad session on line ${index + 1}`);
    assert.match(id, ID, `bad id on line ${index + 1}`);
    assert.ok(!seen.has(id), `duplicate id ${id}`);
    seen.add(id);
    assert.ok(MODES.has(mode), `bad mode for ${id}`);
    assert.match(command, /^[A-Za-z0-9 /+.-]{1,4000}$/, `bad command characters in ${id}`);
    const word = command.trim().split(/\s+/)[0];
    assert.ok(!["quit", "isready"].includes(word), `${id}: quit and isready are reserved by the verifier`);
    rows.push({session, id, mode, command});
  }
  assert.ok(rows.length > 0, "no uci commands");
  return rows;
}

function respond(session, command) {
  try {
    return session.handleCommand(command);
  } catch (error) {
    return [`info string ${error.message}`, "bestmove 0000"];
  }
}

export async function run(root, rows) {
  cleanEnvironment(process.env);
  const head = execFileSync("git", ["rev-parse", "HEAD"], {cwd: root, encoding: "utf8"}).trim();
  assert.equal(head, SOURCE, "Coach2 reference must be the frozen released source");
  const uci = await import(pathToFileURL(join(root, "js/uci/uciengine.js")).href);
  const out = [];
  let current = null;
  let session = null;
  for (const row of rows) {
    if (row.session !== current) {
      current = row.session;
      session = new uci.UciSession();
      assert.deepEqual(session.handleCommand("setoption name OpeningVariety value false"), []);
    }
    const lines = respond(session, row.command);
    const record = {id: row.id, session: row.session, mode: row.mode, command: row.command, lines};
    if (row.mode === "shape") {
      record.legal = session.engine.legalMoveGenerator.generateMoves().map(m => uci.moveToUci(m));
    }
    out.push(record);
  }
  return out;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [root, scriptPath, outPath] = process.argv.slice(2);
  assert.ok(root && scriptPath && outPath, "usage: coach2_uci_reference.mjs <coach2-root> <uci-script.tsv> <out.jsonl>");
  const rows = parseUciScript(readFileSync(scriptPath, "utf8"));
  mkdirSync(dirname(resolve(outPath)), {recursive: true});
  const records = await run(resolve(root), rows);
  writeFileSync(outPath, records.map(r => JSON.stringify(r)).join("\n") + "\n");
  console.log(`exported ${records.length} Coach2 UCI responses`);
}
