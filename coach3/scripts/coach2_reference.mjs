import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {mkdirSync, readFileSync, writeFileSync, existsSync} from "node:fs";
import {resolve, join, dirname} from "node:path";
import {fileURLToPath, pathToFileURL} from "node:url";

export const SOURCE="efc9907e55ab2f4550b71d1cc767c6eb3c0932dd";
export const TESTED_RUST="c7c16d69179e204ebbe2bbaecc41c09379f367bf";
export const CASES=[
  {
    "id": "start",
    "fen": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "moves": []
  },
  {
    "id": "castles",
    "fen": "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
    "moves": [
      "e1g1",
      "e8c8"
    ]
  },
  {
    "id": "twofold",
    "fen": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "moves": [
      "g1f3",
      "g8f6",
      "f3g1",
      "f6g8"
    ]
  },
  {
    "id": "castle-development",
    "fen": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "moves": [
      "e2e4",
      "e7e5",
      "g1f3",
      "b8c6",
      "f1c4",
      "f8c5",
      "e1g1",
      "g8f6",
      "f1e1"
    ]
  },
  {
    "id": "ep",
    "fen": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "moves": [
      "e2e4",
      "a7a6",
      "e4e5",
      "d7d5",
      "e5d6"
    ]
  },
  {
    "id": "underpromotion",
    "fen": "1r5k/P7/8/8/8/8/8/4K3 w - - 0 1",
    "moves": [
      "a7b8n"
    ]
  },
  {
    "id": "castle-dragged",
    "fen": "r2qk2r/ppp2ppp/2p1b3/4p3/4P3/3P1N1P/PPPN1KP1/R1BQ4 b kq - 0 10",
    "moves": []
  },
  {
    "id": "castle-wing",
    "fen": "r1bq1rk1/pppp1ppp/2n2n2/2b1p3/2B1P3/3P1N2/PPP2PPP/RNBQ1R1K b - - 0 6",
    "moves": []
  },
  {
    "id": "castle-walk",
    "fen": "r1bqk2r/pppp1ppp/2n2n2/2b1p3/2B1P3/3P1N2/PPP2PPP/RNBQ1K1R b kq - 0 6",
    "moves": []
  },
  {
    "id": "stopper",
    "fen": "3rr1k1/1bn2p2/1p4pp/2qP4/PpPNPpP1/1R3R1P/5Q2/1B4K1 b - - 1 53",
    "moves": []
  },
  {
    "id": "stopper-rook",
    "fen": "8/8/3r4/3P4/8/8/8/4K2k w - - 0 1",
    "moves": []
  },
  {
    "id": "minor-mg",
    "fen": "r1bq4/ppp2kpp/2np1n2/2b1p3/4P3/2PP4/PP3PPP/RNBQR1K1 w - - 0 10",
    "moves": []
  },
  {
    "id": "minor-eg",
    "fen": "8/5kpp/2n5/2b5/8/8/5PPP/4R1K1 w - - 0 40",
    "moves": []
  },
  {
    "id": "two-knights",
    "fen": "7k/8/8/8/8/8/2NN4/K7 w - - 0 1",
    "moves": []
  },
  {
    "id": "wrong-bishop",
    "fen": "7k/7P/5KB1/8/8/8/8/8 w - - 0 1",
    "moves": []
  },
  {
    "id": "wrong-bishop-defender-pawn",
    "fen": "7k/6p1/6KP/5B2/8/8/8/8 w - - 0 1",
    "moves": []
  },
  {
    "id": "opposite-bishops",
    "fen": "7k/6p1/8/5b2/8/2B5/1P6/K7 w - - 0 1",
    "moves": []
  },
  {
    "id": "promoted-phase",
    "fen": "4k3/qqqq4/8/8/8/8/QQQQ4/4K3 w - - 0 1",
    "moves": []
  },
  {
    "id": "rook-ending",
    "fen": "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "moves": []
  },
  {
    "id": "mop-up",
    "fen": "7k/8/8/8/8/8/Q7/K7 w - - 0 1",
    "moves": []
  },
  {
    "id": "minor-one-pawn",
    "fen": "2n1k2q/8/8/8/8/8/P7/4K2Q w - - 0 1",
    "moves": []
  },
  {
    "id": "minor-two-pawns",
    "fen": "2n1k2q/8/8/8/8/8/PP6/4K2Q w - - 0 1",
    "moves": []
  },
  {
    "id": "minor-three-pawns",
    "fen": "2n1k2q/8/8/8/8/8/PPP5/4K2Q w - - 0 1",
    "moves": []
  },
  {
    "id": "minor-no-queens",
    "fen": "2n1k3/8/8/8/8/8/PP6/4K3 w - - 0 1",
    "moves": []
  },
  {
    "id": "minor-unequal-rooks",
    "fen": "2n1k2q/8/8/8/8/8/PP6/R3K2Q w - - 0 1",
    "moves": []
  },
  {
    "id": "minor-multiple",
    "fen": "2nnk2q/8/8/8/8/2N5/PP6/4K2Q w - - 0 1",
    "moves": []
  },
  {
    "id": "minor-no-pawns",
    "fen": "2n1k2q/8/8/8/8/8/8/4K2Q w - - 0 1",
    "moves": []
  },
  {
    "id": "start-black",
    "fen": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1",
    "moves": []
  }
];
const CATEGORIES=["material","opening","position","king","pawns","mobility","tactics"];
const files=["js/core/board.js","js/core/fen.js","js/core/piece.js","js/engine/evaluation.js","js/engine/evalconstants.js","js/engine/pst.js","js/engine/trappedrook.js","js/engine/attack.js","js/engine/movegen.js","js/engine/legalmovegen.js","js/engine/zobrist.js"];
export function allowedPath(path) {
 if(typeof path!=="string" || /[\\:\x00-\x1f]/.test(path) || path.startsWith("/") || path.split("/").some(p=>!p||["..",".",".git",".codex",".agents"].includes(p)))return false;
 return [".github/workflows/coach3-checks.yml",
 "coach3/scripts/coach2_reference.mjs","coach3/scripts/test_coach2_reference.mjs",
 "coach3/scripts/validate_coach2_reference.py","coach3/scripts/test_coach2_reference.py",
 "coach3/scripts/port_audit_replay.mjs","coach3/scripts/test_port_audit_replay.mjs",
 "coach3/scripts/validate_port_audit.py","coach3/scripts/test_port_audit.py",
 "coach3/reference-inputs/muse-port1-cases.json","coach3/reference-inputs/claude-port1-fixtures.json"].includes(path)
 || (path.startsWith("coach3/")&&path.endsWith(".md"))
 || (path.startsWith("coach3/evidence/")&&path.endsWith(".json"));
}
export function assertPaths(paths) {assert.ok(paths.length&&paths.every(allowedPath),"Reference marker includes protected changes");}
export function cleanEnvironment(env) {
 const keys=Object.keys(env).filter(k=>k.toUpperCase().startsWith("COACH_"));
 assert.deepEqual(keys,[],"Reference must use released defaults,not COACH_ overrides");
}
function git(root,...args){return execFileSync("git",args,{cwd:root,encoding:"utf8"}).trim();}
export function guard() {
 assert.equal(process.env.GITHUB_ACTIONS,"true");
 assert.equal(process.env.GITHUB_REF,"refs/heads/codex/coach-3.0");
 const root=resolve(dirname(fileURLToPath(import.meta.url)),"../..");
 assert.equal(git(root,"rev-parse","HEAD"),process.env.GITHUB_SHA);
 git(root,"merge-base","--is-ancestor",TESTED_RUST,process.env.GITHUB_SHA);
 const diff=execFileSync("git",["diff","--no-renames","--name-only","-z",TESTED_RUST,process.env.GITHUB_SHA,"--"],{cwd:root,encoding:"utf8"});
 const paths=diff.split("\0").filter(Boolean);assertPaths(paths);
 return {status:"PASS",testedRust:TESTED_RUST,head:process.env.GITHUB_SHA,paths,rustBuildsSearchesGames:0};
}
export function flipFen(fen) {
 const [pieces,side,castle,ep,half,full]=fen.split(" ");
 const invert=c=>c===c.toUpperCase()?c.toLowerCase():c.toUpperCase();
 const rows=pieces.split("/").reverse().map(r=>[...r].map(c=>/[a-z]/i.test(c)?invert(c):c).join(""));
 const rights=castle==="-"?"-":[...castle].map(invert).sort((a,b)=>"KQkq".indexOf(a)-"KQkq".indexOf(b)).join("");
 return [rows.join("/"),side==="w"?"b":"w",rights,ep==="-"?"-":ep[0]+(9-Number(ep[1])),half,full].join(" ");
}
export function flipMove(move){return move[0]+(9-Number(move[1]))+move[2]+(9-Number(move[3]))+move.slice(4);}
export function corpus(){
 return CASES.flatMap(c=>[c,{id:c.id+"-flip",fen:flipFen(c.fen),moves:c.moves.map(flipMove),flipOf:c.id}]);
}
export function numericLeaves(value,prefix="") {
 const rows={};
 for(const [key,x] of Object.entries(value)) {
  const path=prefix?prefix+"."+key:key;
  if(typeof x==="number"){assert.ok(Number.isFinite(x),"Nonfinite "+path);rows[path]=x;}
  else {assert.ok(x&&typeof x==="object"&&!Array.isArray(x),"Nonnumeric score "+path);Object.assign(rows,numericLeaves(x,path));}
 }
 return rows;
}
export function validateScore(score,fast) {
 numericLeaves(score);
 assert.equal(score.total,fast,"numeric/object evaluator disagreement");
 const raw=CATEGORIES.reduce((n,k)=>n+score[k].total,0);
 const scaled=score.endgameScale===64?raw:Math.trunc(raw*score.endgameScale/64);
 assert.equal(score.total,scaled,"category/scale reconstruction");
 return raw;
}
export const ROLLBACK_KEYS=Object.freeze(["COACH_STOPPER_CAP","COACH_CASTLE_HISTORY_FIX","COACH_TRAPPED_ROOK","COACH_ENDGAME_SCALING","COACH_MINOR_IMBALANCE","COACH_MINOR_FOR_PAWNS"]);
export function cleanRollbackEnvironment(env,key) {
 assert.ok(ROLLBACK_KEYS.includes(key),"Unsupported rollback");
 const keys=Object.keys(env).filter(k=>k.toUpperCase().startsWith("COACH_"));
 assert.deepEqual(keys,[key],"Exactly the declared rollback is permitted");
 assert.equal(env[key],"0","Only released off/rollback value supported");
}
let loadedRole=null;
export async function loadReference(root,rollback=null) {
 root=resolve(root);
 if(rollback===null)cleanEnvironment(process.env);else cleanRollbackEnvironment(process.env,rollback);
 const role=rollback??"default";
 assert.ok(loadedRole===null||loadedRole===role,"Different reference settings require a fresh process");
 assert.equal(git(root,"rev-parse","HEAD"),SOURCE,"Wrong Coach2 reference");
 assert.equal(git(root,"status","--porcelain","--untracked-files=no"),"","Modified Coach2 reference");
 const imported={};
 for(const [name,file] of Object.entries({
 Board:"js/core/board.js",FEN:"js/core/fen.js",MoveGenerator:"js/engine/movegen.js",
 LegalMoveGenerator:"js/engine/legalmovegen.js",Zobrist:"js/engine/zobrist.js",
 Evaluation:"js/engine/evaluation.js",square:"js/core/square.js",
 pst:"js/engine/pst.js",constants:"js/engine/evalconstants.js",piece:"js/core/piece.js"})){
 const mod=await import(pathToFileURL(join(root,file)).href);imported[name]=mod.default??mod;
 }
 loadedRole=role;imported.root=root;return imported;
}
function state(r,b) {return JSON.stringify({
 fen:r.FEN.export(b),squares:b.squares,white:b.whitePieces,black:b.blackPieces,
 material:[b.whiteMaterial,b.blackMaterial],psq:[b.psqMG,b.psqEG,b.phaseUnits],
 hash:[b.hashLo,b.hashHi],repetition:[b.repLo,b.repHi],historyLength:b.moveHistory.length
});}
function engine(r,fen){
 const b=new r.Board(),z=new r.Zobrist();z.initialize();b.attachZobrist(z);r.FEN.import(b,fen);
 return {b,legal:new r.LegalMoveGenerator(b,new r.MoveGenerator(b)),e:new r.Evaluation(b)};
}
function uci(r,m) {return r.square.algebraic(m.fromSquare)+r.square.algebraic(m.toSquare)+(m.isPromotion()?["","p","n","b","r","q","k"][Math.abs(m.promotedPiece)]:"");}
export function recordFixture(r,fixture) {
 const {b,legal,e}=engine(r,fixture.fen);
 for(const text of fixture.moves){
  const move=legal.generateMoves().find(m=>uci(r,m)===text);
  assert.ok(move,"Illegal reference history "+fixture.id+" "+text);b.makeMove(move);
 }
 const before=state(r,b);
 const legalMoves=legal.generateMoves().map(m=>uci(r,m)).sort();
 assert.equal(state(r,b),before,"legal generation mutated core state");
 const fast=e.evaluateTotal(),score=e.evaluate(),rawTotal=validateScore(score,fast);
 assert.deepEqual(e.evaluate(),score,"warm breakdown drift");
 assert.equal(e.evaluateTotal(),fast,"warm numeric drift");
 assert.equal(state(r,b),before,"evaluation mutated core state");
 const psq=[b.psqMG,b.psqEG,b.phaseUnits];b.recomputePsq();
 assert.deepEqual([b.psqMG,b.psqEG,b.phaseUnits],psq,"incremental state differs from recomputation");
 assert.equal(e.gamePhase(),e.gamePhaseFromLists(),"phase list mismatch");
 const finalFen=r.FEN.export(b),fresh=engine(r,finalFen);
 assert.deepEqual(fresh.e.evaluate(),score,"FEN replay loses evaluation state");
 return {
 id:fixture.id,flipOf:fixture.flipOf??null,source:SOURCE,initialFen:fixture.fen,moves:fixture.moves,
 finalFen,sideToMove:finalFen.split(" ")[1],scoreConvention:"white-relative centipawns",
 phase:e.gamePhase(),phaseUnits:b.phaseUnits,psqMG:b.psqMG,psqEG:b.psqEG,
 whiteMaterial:b.whiteMaterial,blackMaterial:b.blackMaterial,
 rawMaterial:b.whiteMaterial-b.blackMaterial,minorImbalance:e.minorImbalance(),
 rawTotal,score,leaves:numericLeaves(score),legalMoves,
 repetitionCount:b.repetitionCount(),isThreefold:b.isThreefoldRepetition(),
 passers:{
 white:[...e.computePassedPawnSquares(b.whitePieces.pawns,b.blackPieces.pawns,true)].map(s=>r.square.algebraic(s)).sort(),
 black:[...e.computePassedPawnSquares(b.blackPieces.pawns,b.whitePieces.pawns,false)].map(s=>r.square.algebraic(s)).sort()
 },
 semantics:"castling-history labels are position/right heuristics,not an extra historical board flag; full move history retained for search"
 };
}
export function referenceParameters(r) {
 return {source:SOURCE,constants:r.constants.Eval,pieceValues:r.piece.PieceValue,
 staticSettings:Object.fromEntries(Object.getOwnPropertyNames(r.Evaluation).filter(k=>/^[A-Z][A-Z0-9_]*$/.test(k)).map(k=>[k,r.Evaluation[k]])),
 pst:Object.fromEntries(Object.entries(r.pst).filter(([,v])=>Array.isArray(v)||ArrayBuffer.isView(v)).map(([k,v])=>[k,Array.from(v)]))};
}
export async function exportReference(root,out) {
 assert.equal(process.env.GITHUB_ACTIONS,"true","Cloud-only reference export");
 assert.ok(!existsSync(out),"Fresh output directory required");
 const r=await loadReference(root),rows=corpus().map(c=>recordFixture(r,c));
 const byId=new Map(rows.map(x=>[x.id,x]));
 const symmetry=rows.filter(x=>x.flipOf).map(row=>{
  const original=byId.get(row.flipOf);
  return {id:row.id,original:row.flipOf,totalSum:row.score.total+original.score.total,
  componentSums:Object.fromEntries(Object.keys(row.leaves).map(k=>[k,row.leaves[k]+original.leaves[k]]))};
 });
 mkdirSync(out,{recursive:false});
 writeFileSync(join(out,"reference.jsonl"),rows.map(x=>JSON.stringify(x)).join("\n")+"\n");
 const parameters=referenceParameters(r);
 writeFileSync(join(out,"parameters.json"),JSON.stringify(parameters,null,2)+"\n");
 const report={status:"PASS",source:SOURCE,head:process.env.GITHUB_SHA,node:process.version,
 rows:rows.length,baseCases:CASES.length,defaultsOnly:true,searchesGamesRustBuilds:0,
 sourceFiles:files.map(path=>({path,sha256:createHash("sha256").update(readFileSync(join(root,path))).digest("hex")})),
 symmetry,interpretation:"Reference behavior,not Rust parity or strength acceptance. Existing rounding asymmetries are reported,not silently fixed."};
 writeFileSync(join(out,"report.json"),JSON.stringify(report,null,2)+"\n");
 console.log(JSON.stringify(report,null,2));return report;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const [mode,root,out,...extra]=process.argv.slice(2);
 if(mode==="guard"&&!root)console.log(JSON.stringify(guard(),null,2));
 else if(mode==="export"&&root&&out&&!extra.length)await exportReference(root,resolve(out));
 else throw Error("Usage: coach2_reference.mjs guard | export REFERENCE_ROOT NEW_OUTPUT");
}
