"""Trace the stored PV and mate-entry replacement in a disposable copy only."""
import json, shutil
from pathlib import Path
from followup import run, build, observe, OUT, ROOT, SRC
def main():
    copy=ROOT/".pvwalk-trace"
    shutil.copytree(SRC,copy,ignore=shutil.ignore_patterns("target"))
    p=copy/"src/coach2_search/tt.rs";s=p.read_text()
    needle="        self.used[index / 64] |= 1 << (index % 64);"
    assert s.count(needle)==1
    trace=r'''
        if used && is_mate_score(slot.entry.score) {
            eprintln!("MATE_REPLACE\t{}\t{}\t{}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{:?}\t{}\t{}",
                slot.key, slot.entry.depth, slot.entry.score, slot.age, slot.entry.flag,
                slot.entry.mv.map_or("-".to_string(), |m| m.uci()),
                key, depth, score, flag, age, mv.map_or("-".to_string(), |m| m.uci()));
        }
'''
    p.write_text(s.replace(needle,trace+needle))
    p=copy/"src/coach2_search/search.rs";s=p.read_text()
    old='''        for _ in 0..64 {
            let Some(entry) = self.tt.probe(self.pos.hash()) else {
                break;
            };
'''
    new='''        for pv_ply in 0..64 {
            eprintln!("PV_PROBE\\t{}\\t{}\\t{}", pv_ply, self.pos.hash(), self.pos.board());
            let Some(entry) = self.tt.probe(self.pos.hash()) else {
                eprintln!("PV_END\\tmissing\\t{}\\t{}", pv_ply, self.pos.hash());
                break;
            };
            eprintln!("PV_ENTRY\\t{}\\t{}\\t{}\\t{}\\t{:?}\\t{}", pv_ply, self.pos.hash(),
                entry.depth, score_from_tt(entry.score, pv_ply), entry.flag,
                entry.mv.map_or("-".to_string(), |m| m.uci()));
'''
    assert s.count(old)==1
    p.write_text(s.replace(old,new))
    trace_exe=build(copy,"pvwalk-trace","corrhist-mateguard-medium,coach3-king-safety")["uci"]
    ordinary=build(SRC,"normal-pvwalk","corrhist-mateguard-medium,coach3-king-safety")["uci"]
    records=[]
    for h,d in [(16,11),(16,13),(64,11),(64,12)]:
        # observe() records stdout but ordinary stderr isn't retained, so call with same batch explicitly.
        from followup import position, board
        import chess, subprocess
        data="\n".join(["uci","setoption name Hash value "+str(h),
            "setoption name OpeningVariety value false","setoption name KingSafety value true",
            "ucinewgame","setoption name Clear Hash value true",position(),"go depth "+str(d),"quit"])+"\n"
        done=run([str(trace_exe)],input=data,text=True,capture_output=True,timeout=300)
        (OUT/("pvwalk-h%d-d%d.stderr.tsv"%(h,d))).write_text(done.stderr)
        (OUT/("pvwalk-h%d-d%d.stdout.txt"%(h,d))).write_text(done.stdout)
        entries=[];probes=[];replacements=[]
        for line in done.stderr.splitlines():
            x=line.split("\t")
            if x[0]=="PV_ENTRY":
                entries.append({"ply":int(x[1]),"key":x[2],"depth":int(x[3]),"score":int(x[4]),"flag":x[5],"move":x[6]})
            elif x[0]=="PV_PROBE":probes.append({"ply":int(x[1]),"key":x[2],"fen":x[3]})
            elif x[0]=="MATE_REPLACE":
                replacements.append({"oldKey":x[1],"oldDepth":int(x[2]),"oldScore":int(x[3]),"oldAge":int(x[4]),
                    "oldFlag":x[5],"oldMove":x[6],"newKey":x[7],"newDepth":int(x[8]),"newScore":int(x[9]),
                    "newFlag":x[10],"newAge":int(x[11]),"newMove":x[12]})
        keys={r["key"] for r in probes}
        relevant=[r for r in replacements if r["oldKey"] in keys or r["newKey"] in keys]
        from followup import observe
        # Explicitly compare against uninstrumented build's complete raw output.
        baseline=observe(ordinary,d,h,True)
        assert done.stdout==baseline["stdout"],"Instrumentation changed engine output"
        row={k:v for k,v in baseline.items() if k!="stdout"}
        row.update({"hashMB":h,"entries":entries,"probes":probes,
                    "relevantMateReplacements":relevant,"totalMateReplacements":len(replacements),
                    "traceDoesNotChangeOutput":True})
        records.append(row)
        dump={"rows":records,"warning":"Traced time excluded; recorded timing comes from a separate ordinary search. No engine source changed in Git."}
        (OUT/"pvwalk-summary.json").write_text(json.dumps(dump,indent=2)+"\n")
        print("PVWALK "+json.dumps(row),flush=True)
if __name__=="__main__":main()
