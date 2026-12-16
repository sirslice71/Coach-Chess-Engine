import test from "node:test";
import assert from "node:assert/strict";
import {GROUPS,groupOf,workerEnvironment,checkObservations} from "./port_audit_replay.mjs";
import {allowedPath,cleanRollbackEnvironment,ROLLBACK_KEYS} from "./coach2_reference.mjs";
test("worker environments isolate defaults and exactly one declared rollback",()=>{
 const parent={PATH:"keep",GITHUB_ACTIONS:"true",COACH_STOPPER_CAP:"0",coach_minor_imbalance:"0"};
 assert.deepEqual(workerEnvironment(parent,"default"),{PATH:"keep",GITHUB_ACTIONS:"true"});
 for(const key of ROLLBACK_KEYS) {
  const env=workerEnvironment(parent,key);cleanRollbackEnvironment(env,key);
  assert.equal(groupOf({env:{[key]:"0"}}),key);
 }
 assert.equal(GROUPS.length,7);assert.equal(groupOf({env:{}}),"default");
 for(const bad of ["","COACH_SEE_PRUNING","COACH_STOPPER_CAP=0"])assert.throws(()=>workerEnvironment(parent,bad));
});
test("rollback boundary rejects hidden combined or nonzero overrides",()=>{
 for(const env of [{},{COACH_STOPPER_CAP:"1"},{COACH_STOPPER_CAP:"0",COACH_SEE_PRUNING:"0"},{coach_stopper_cap:"0"}])assert.throws(()=>cleanRollbackEnvironment(env,"COACH_STOPPER_CAP"));
 assert.throws(()=>groupOf({env:{COACH_STOPPER_CAP:"0",COACH_MINOR_IMBALANCE:"0"}}));
});
test("observed fields fail on mismatch and search claims remain explicitly pending",()=>{
 const input=[{id:"ORACLE-FAILHARD-ROOT-ROWS",coach2_v2_observed:{total:12,flip_total:-11,depth:9}}];
 const rows=[{id:"claude:ORACLE-FAILHARD-ROOT-ROWS",score:{total:12}},{id:"claude:ORACLE-FAILHARD-ROOT-ROWS~flip",score:{total:-11}}];
 const result=checkObservations(input,rows);
 assert.equal(result.checked.length,2);assert.equal(result.pending.length,1);
 rows[0].score.total=13;assert.throws(()=>checkObservations(input,rows));
 assert.throws(()=>checkObservations(input,[]));
});
test("reference-only guard allows named audit inputs but not Rust or arbitrary scripts",()=>{
 for(const path of ["coach3/scripts/port_audit_replay.mjs","coach3/scripts/validate_port_audit.py","coach3/reference-inputs/muse-port1-cases.json","coach3/reference-inputs/claude-port1-fixtures.json"])assert.equal(allowedPath(path),true);
 for(const path of ["coach3/src/coach2_eval/mod.rs","coach3/scripts/run-anything.mjs","coach3/reference-inputs/unknown.json","coach3/reference-inputs/../x.json"])assert.equal(allowedPath(path),false);
});

test("unknown and misspelled observations cannot silently become pending",()=>{
 assert.throws(()=>checkObservations([{id:"sample",coach2_v2_observed:{totla:1}}],[]));
 assert.throws(()=>checkObservations([{id:"sample",coach2_v2_observed:{depth:3}}],[]));
 assert.throws(()=>checkObservations([{id:"INPUT-ILLEGAL-NONMOVER-IN-CHECK",expected_correct:{accepted:false},coach2_v2_observed:{typo:true}}],[]));
 const ok=checkObservations([{id:"R50-ROOT-MATED-CONTROL",coach2_v2_observed:{stopReason:"nomoves"}}],[]);
 assert.equal(ok.pending.length,1);assert.equal(ok.checked.length,0);
});
