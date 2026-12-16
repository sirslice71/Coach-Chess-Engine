import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {readFileSync,writeFileSync,mkdirSync,existsSync} from "node:fs";
import {join,resolve} from "node:path";
import {fileURLToPath} from "node:url";
import {SOURCE,ROLLBACK_KEYS,loadReference,recordFixture,referenceParameters} from "./coach2_reference.mjs";

export const GROUPS=Object.freeze(["default",...ROLLBACK_KEYS]);
export function groupOf(row) {
 const keys=Object.keys(row.env);
 if(keys.length===0)return "default";
 assert.equal(keys.length,1);assert.ok(ROLLBACK_KEYS.includes(keys[0]));
 assert.equal(row.env[keys[0]],"0");return keys[0];
}
export function workerEnvironment(parent,group){
 assert.ok(GROUPS.includes(group),"Unknown group");
 const result=Object.fromEntries(Object.entries(parent).filter(([key])=>!key.toUpperCase().startsWith("COACH_")));
 if(group!=="default")result[group]="0";return result;
}
function readApproved(path){
 const data=JSON.parse(readFileSync(path,"utf8"));
 assert.equal(data.status,"PASS");assert.equal(data.source,SOURCE);
 assert.equal(data.rows.length,167);assert.equal(data.rejected.length,1);
 assert.equal(new Set(data.rows.map(r=>r.id)).size,167);
 return data;
}
const PENDING=Object.freeze({
 "ROUND-INTDIV-HAZARD":["total_if_taper_truncates"],
 "R50-MATE-PRECEDENCE-IN-TREE":["depth3_best","score_white_relative","same_position_halfmove0"],
 "R50-ROOT-MATED-CONTROL":["score_white_relative","stopReason"],
 "ORACLE-FAILHARD-ROOT-ROWS":["depth","rows"],
 "INPUT-ILLEGAL-NONMOVER-IN-CHECK":["accepted","bestmove"]
});
export function checkObservations(fixtures,records) {
 const byId=new Map(records.map(r=>[r.id,r])),checked=[],pending=[];
 const paths={total:"score.total",pawnShield:"score.king.pawnShield",stopperQuality:"score.pawns.stopperQuality",
 passed:"score.pawns.passed",pawns_total:"score.pawns.total",castlingLiveReadiness:"score.opening.castlingLiveReadiness",
 castlingCompleteHistory:"score.opening.castlingCompleteHistory",castlingAbortedHistory:"score.opening.castlingAbortedHistory",
 endgameScale:"score.endgameScale",bishopPair:"score.position.bishopPair",phaseUnits:"phaseUnits",
 repetitionCount:"repetitionCount",isThreefold:"isThreefold",passed_white:"passers.white",passed_black:"passers.black"};
 for(const fixture of fixtures) {
  for(const [field,wanted] of Object.entries(fixture.coach2_v2_observed)) {
   let key=field,flip=false;
   if(key.startsWith("flip_")){key=key.slice(5);flip=true;}
   const path=paths[key];
   if(!path||fixture.expected_correct?.accepted===false) {
    assert.ok(PENDING[fixture.id]?.includes(field),"Unknown observation field or unapproved pending claim: "+fixture.id+" "+field);
    pending.push({id:fixture.id,field,reason:"Search,shadow-treatment or intentionally invalid-input observation;not executed here"});continue;
   }
   const id="claude:"+fixture.id+(flip?"~flip":"");
   const row=byId.get(id);assert.ok(row,"Missing observed row "+id);
   const actual=path.split(".").reduce((value,k)=>value[k],row);
   assert.deepEqual(actual,wanted,"Reported observation differs: "+fixture.id+" "+field);
   checked.push({id:fixture.id,field,actual});
  }
 }
 return {checked,pending};
}
async function worker(root,approvedPath,group,out,digest){
 assert.equal(process.env.GITHUB_ACTIONS,"true");
 assert.ok(GROUPS.includes(group));
 const bytes=readFileSync(approvedPath);
 assert.equal(createHash("sha256").update(bytes).digest("hex"),digest,"Approval changed");
 const approved=readApproved(approvedPath);
 const selected=approved.rows.filter(r=>groupOf(r)===group);
 assert.ok(selected.length>0);
 const r=await loadReference(root,group==="default"?null:group);
 const records=selected.map(item=>{
  const row=recordFixture(r,item);
  assert.equal(row.finalFen,item.expectedFen,"Approved final FEN mismatch");
  assert.deepEqual(row.legalMoves,item.legalMoves,"Approved legal moves mismatch");
  return {...row,env:item.env,origin:item.origin,sourceID:item.sourceID};
 });
 const result={group,pid:process.pid,source:SOURCE,records,parameters:group==="default"?referenceParameters(r):null};
 writeFileSync(out,JSON.stringify(result));
}
async function run(root,approvedPath,fixturesPath,out){
 assert.equal(process.env.GITHUB_ACTIONS,"true");assert.ok(!existsSync(out),"Fresh audit output required");
 const approved=readApproved(approvedPath),fixtures=JSON.parse(readFileSync(fixturesPath,"utf8"));
 const digest=createHash("sha256").update(readFileSync(approvedPath)).digest("hex");
 mkdirSync(out);writeFileSync(join(out,"status.txt"),"INCOMPLETE\n");
 const results=[];
 try {
  for(const group of GROUPS) {
   const path=join(out,"worker-"+group+".json");
   execFileSync(process.execPath,[fileURLToPath(import.meta.url),"worker",root,approvedPath,group,path,digest],
    {encoding:"utf8",env:workerEnvironment(process.env,group),timeout:120000,maxBuffer:1024*1024,windowsHide:true});
   const result=JSON.parse(readFileSync(path,"utf8"));
   assert.equal(result.group,group);assert.equal(result.source,SOURCE);results.push(result);
  }
  // Each group used a separate execFileSync launch; OS PID reuse is allowed.
  const records=results.flatMap(r=>r.records);
  assert.equal(records.length,167);assert.equal(new Set(records.map(r=>r.id)).size,167);
  const observations=checkObservations(fixtures,records),byId=new Map(records.map(r=>[r.id,r]));
  const museAnchors={"stopper.passers":57,"stopper.passers.flipfile":-56,"round.shield.p20":907,
   "round.shield.p20~flip":-906,"round.kingrook.p23":173,"round.kingrook.p23~flip":-172};
  for(const [id,total] of Object.entries(museAnchors))assert.equal(byId.get("muse:"+id).score.total,total,"Muse documented total differs");
  const rollbackEffects=records.filter(r=>groupOf(r)!=="default").map(row=>{
   const base=byId.get("muse:"+row.sourceID.split("@")[0]);assert.ok(base);
   const changed=Object.keys(row.leaves).filter(k=>row.leaves[k]!==base.leaves[k]);
   assert.ok(changed.length,"Rollback unexpectedly has no observed effect");
   return {id:row.id,group:groupOf(row),baseline:base.id,baselineTotal:base.score.total,rollbackTotal:row.score.total,changed};
  });
  assert.equal(rollbackEffects.length,13);
  const pairs=records.filter(r=>r.flipOf&&groupOf(r)==="default").map(row=>{
   const other=byId.get(row.flipOf);assert.ok(other,"Missing colour pair");
   return {id:row.id,original:other.id,totalSum:row.score.total+other.score.total,
    changed:Object.fromEntries(Object.keys(row.leaves).filter(k=>k!=="endgameScale"&&row.leaves[k]+other.leaves[k]!==0).map(k=>[k,row.leaves[k]+other.leaves[k]]))};
  });
  writeFileSync(join(out,"records.jsonl"),records.map(r=>JSON.stringify(r)).join("\n")+"\n");
  writeFileSync(join(out,"parameters.json"),JSON.stringify(results[0].parameters,null,2)+"\n");
  const report={status:"PASS",source:SOURCE,head:process.env.GITHUB_SHA,node:process.version,approvalSha256:digest,
   groups:results.map(r=>({group:r.group,pid:r.pid,rows:r.records.length})),
   defaultRows:154,rollbackRows:13,rejectedBeforeCoach2:approved.rejected,observations,museDocumentedTotalsChecked:6,
   rollbackEffects,pairs,searchesGamesRustBuilds:0,
   limits:"Regenerated Muse cases,not original112-row full-value or output-byte comparison. Pending observations explicitly listed;no search or shadow fixes."};
  writeFileSync(join(out,"report.json"),JSON.stringify(report,null,2)+"\n");
  writeFileSync(join(out,"status.txt"),"PASS: 167 legal evaluation rows; one illegal fixture rejected before Coach2\n");
  console.log(JSON.stringify(report,null,2));
 }catch(error){writeFileSync(join(out,"status.txt"),"FAIL: "+error.message+"\n");throw error;}
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const [mode,...args]=process.argv.slice(2);
 if(mode==="worker"&&args.length===5)await worker(...args);
 else if(mode==="run"&&args.length===4)await run(...args);
 else throw Error("Usage: port_audit_replay.mjs run ROOT APPROVED FIXTURES NEW_OUTPUT");
}
