// Frozen released implementation is the oracle; no released files are changed.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {mkdirSync,writeFileSync} from "node:fs";
import {dirname,join,resolve} from "node:path";
import {pathToFileURL} from "node:url";
import {SOURCE,cleanEnvironment} from "./coach2_reference.mjs";
const [rootArg,outArg]=process.argv.slice(2);
const root=resolve(rootArg),out=resolve(outArg);
cleanEnvironment(process.env);
assert.equal(execFileSync("git",["rev-parse","HEAD"],{cwd:root,encoding:"utf8"}).trim(),SOURCE);
execFileSync("git",["diff","--exit-code","HEAD"],{cwd:root});
const uci=await import(pathToFileURL(join(root,"js/uci/uciengine.js")).href);
const session=new uci.UciSession();
const respond=command=>{try{return session.handleCommand(command);}catch(e){return ["info string "+e.message,"bestmove 0000"];}};
respond("setoption name Hash value 1");
const fen="rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const clock="go wtime 180000 btime 180000 winc 1000 binc 1000";
const scenarios=[];
const add=(id,commands,go="go movetime 25")=>scenarios.push({id,commands,go});
add("fresh",[]);
add("default-options",["uci","position startpos"]);
add("newgame",["ucinewgame"]);
add("start",["position startpos"],clock);
add("fen-start",["position fen "+fen]);
add("fen-counters",["position fen "+fen.replace("0 1","7 90")]);
for(const first of ["a2a3","a2a4","b2b3","b2b4","c2c3","c2c4","d2d3","d2d4","e2e3","e2e4","f2f3","f2f4","g2g3","g2g4","h2h3","h2h4","b1a3","b1c3","g1f3","g1h3"]){
  add("reply-"+first,["position startpos moves "+first],clock);
}
respond("position startpos moves e2e4 c7c6");
for(const m of session.engine.legalMoveGenerator.generateMoves()){
  add("caro-"+uci.moveToUci(m),["position startpos moves e2e4 c7c6 "+uci.moveToUci(m)],clock);
}
for(const go of ["go depth 1","go depth 1 movetime 25","go movetime 25 depth","go wtime abc btime 25","go movetime abc","go movetime 0","go wtime 50","go movetime","go","go infinite","go ponder","go nodes 1","go mate 1","go searchmoves e2e4"]){
  add("go-"+scenarios.length,["position startpos"],go);
}
for(const pos of [
 "position startpos moves e2e4 e7e5",
 "position startpos moves g1f3 g8f6 f3g1 f6g8",
 "position startpos moves e2e4 e7e5 g1f3",
 "position startpos moves d2d4 c7c6 e2e4",
 "position fen rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
 "position fen "+fen.replace("w KQkq","b KQkq"),
 "position fen "+fen.replace("w KQkq","w Kkq"),
]){
 add("gating-"+scenarios.length,[pos]);
}
add("unsupported-position-clears",["position startpos","position foo"]);
add("newgame-clears",["position startpos","ucinewgame"]);
add("hash-keeps-line",["position startpos","setoption name Clear Hash","setoption name Hash value 1"]);
add("telemetry-book",["setoption name Telemetry value true","position startpos"]);
for(const name of ["OpeningVariety","OpeningCaroD5"]){
 for(const value of ["true","false","TRUE","FALSE","maybe","1",""]){
  add(name+"-"+scenarios.length,["setoption name "+name+" value false","setoption name "+name+" value "+value,"uci",
    name==="OpeningVariety"?"position startpos":"position startpos moves e2e4 c7c6 d2d4"]);
 }
}
for(const bad of ["","; ;","start e4 50","start: e4","start: e4 -5","start: e4 0","e4: d4 10","Qh5: e5 10","start: e5 50",
 "start: e4 Infinity","start: e4 NaN","start: e4 1_0","start: e4 +0x10","start: e4 0x","start: e4 0xg","start: e4 1e309",
 "start: e4 1,","start:","start: e4 1 extra","e4: c6 0, e5 0","START: e4 -0"]){
 add("bad-weights-"+scenarios.length,["setoption name OpeningWeights value start: d4 1","setoption name OpeningWeights value "+bad,"position startpos"]);
}
for(const table of [
 "start: g1f3 1; g1f3: g8f6 1",
 "start: e4 0, d4 .25, c4 7.5e-1",
 "start: e4 0x10, d4 0b10, c4 0o10, Nf3 +.5",
 "start: e4 1; START: Nf3 1",
 "e4: c6 1",
 "start: e4 1e308, d4 1e308",
 "start: e4 5e-324, d4 5e-324",
 "start: e4 0x200000000000011, d4 0x200000000000001",
 "start:\u00a0e4\u00a01",
 "e4: c6 1; e2e4: e5 1",
]){
 for(const pos of ["position startpos","position startpos moves e2e4","position startpos moves g1f3"]){
  add("custom-"+scenarios.length,["setoption name OpeningWeights value "+table,pos]);
 }
}
add("vertical-tab-boolean",["setoption name OpeningVariety\u000bvalue FALSE","uci","position startpos"]);
add("unicode-boolean",["setoption name OpeningVariety\ufeffvalue FALSE","uci","position startpos"]);
add("unicode-bad-number",["setoption name OpeningWeights value start: e4 1\u0085","position startpos"]);
const records=[];
for(const scenario of scenarios){
 // Reset settings explicitly;ucinewgame alone must preserve table/toggles.
 for(const c of ["setoption name OpeningVariety value true","setoption name OpeningCaroD5 value true",
  "setoption name OpeningWeights value "+uci.DEFAULT_OPENING_WEIGHTS,"setoption name Telemetry value false","ucinewgame"]){
  assert.deepEqual(respond(c),[]);
 }
 const setup=scenario.commands.map(command=>({command,lines:respond(command)}));
 const legal=session.engine.legalMoveGenerator.generateMoves().map(uci.moveToUci);
 let searched=false;
 session.engine.search.bestMove=()=>{searched=true;session.engine.search.lastSearchScore=0;
  const move=session.engine.legalMoveGenerator.generateMoves()[0];
  return {move,notation:move?.toString(),depth:1,nodes:0,pv:move?[move]:[]};};
 // Enumerate a uniform grid including all default weighted boundaries.
 const outcomes=new Map();
 for(let i=0;i<=100;i++){
  session.openingRng=()=>i===100?0.9999999999999999:i/100;
  const lines=respond(scenario.go);
  outcomes.set(JSON.stringify(lines),lines);
  if(!lines.includes("info string OpeningVariety move (no search)"))break;
 }
 const choices=[...outcomes.values()];
 records.push({...scenario,setup,legal,book:choices[0].includes("info string OpeningVariety move (no search)"),searched,outcomes:choices});
}
mkdirSync(dirname(out),{recursive:true});
writeFileSync(out,JSON.stringify({source:SOURCE,records,defaultWeights:uci.DEFAULT_OPENING_WEIGHTS},null,2)+"\n");
console.log(JSON.stringify({source:SOURCE,cases:records.length,bookCases:records.filter(r=>r.book).length,searchCases:records.filter(r=>r.searched).length}));
