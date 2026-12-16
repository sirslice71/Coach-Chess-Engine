import test from "node:test";
import assert from "node:assert/strict";
import {allowedPath,assertPaths,cleanEnvironment,flipFen,flipMove,corpus,CASES,numericLeaves,validateScore,loadReference,recordFixture} from "./coach2_reference.mjs";
test("guard rejects protected or noncanonical paths",()=>{
 for(const path of ["coach3/src/search.rs","coach3/Cargo.toml","coach3/tests/bench.rs","js/engine/evaluation.js","main","coach3/a/../x.md","coach3//x.md","coach3/.git/x.md","C:/x.md","coach3\\x.md","/coach3/x.md","coach3/a\nx.md"])assert.equal(allowedPath(path),false,path);
 for(const path of ["coach3/CONTINUOUS-GOAL.md","coach3/scripts/coach2_reference.mjs",".github/workflows/coach3-checks.yml"])assert.equal(allowedPath(path),true,path);
 assert.throws(()=>assertPaths([]));assert.throws(()=>assertPaths(["coach3/src/search.rs"]));
});
test("reference environment rejects every engine override",()=>{
 cleanEnvironment({PATH:"x",COACH2_REFERENCE_ROOT:"x"});
 for(const key of ["COACH_STOPPER_CAP","COACH_ENDGAME_SCALING","COACH_PAWN_STRUCTURE_CACHE","COACH_FUTURE_UNKNOWN"])assert.throws(()=>cleanEnvironment({[key]:"0"}));
});
test("rank-colour flip is involutive including EP rights and underpromotion",()=>{
 for(const row of CASES){assert.equal(flipFen(flipFen(row.fen)),row.fen);for(const m of row.moves)assert.equal(flipMove(flipMove(m)),m);}
 assert.equal(flipMove("a7b8n"),"a2b1n");
 assert.equal(flipFen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 7 9"),"4k3/8/8/8/3Pp3/8/8/4K3 b - d3 7 9");
});
test("fixed corpus has 20 distinct IDs and both colours per case",()=>{
 const rows=corpus();assert.equal(rows.length,40);assert.equal(new Set(rows.map(x=>x.id)).size,40);
 assert.equal(rows.filter(x=>x.flipOf).length,20);assert.ok(CASES.some(x=>x.moves.length>0));
});
function score(){return Object.fromEntries([...["material","opening","position","king","pawns","mobility","tactics"].map(k=>[k,{total:0}]),["total",0],["endgameScale",64]]);}
test("numeric/category/scale gates reject false or nonfinite oracle data",()=>{
 const good=score();assert.equal(validateScore(good,0),0);
 good.material.total=-9;good.endgameScale=8;good.total=-1;assert.equal(validateScore(good,-1),-9);
 assert.throws(()=>validateScore(good,-2));
 good.total=0;assert.throws(()=>validateScore(good,0));
 good.material.total=NaN;assert.throws(()=>numericLeaves(good));
 assert.throws(()=>numericLeaves({total:"12"}));
});
test("frozen reference full-history replay and cold/warm/reimport invariants",async()=>{
 assert.ok(process.env.COACH2_REFERENCE_ROOT,"Pinned reference required;never skip");
 const r=await loadReference(process.env.COACH2_REFERENCE_ROOT);
 for(const fixture of corpus()) {
  const row=recordFixture(r,fixture);
  assert.equal(row.source,"efc9907e55ab2f4550b71d1cc767c6eb3c0932dd");
  assert.ok(row.phase>=0&&row.phase<=24);
  assert.equal(row.score.total,row.leaves.total);
 }
 assert.throws(()=>recordFixture(r,{id:"illegal",fen:CASES[0].fen,moves:["e2e5"]}));
});
