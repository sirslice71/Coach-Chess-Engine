"""PV-only candidate probe; score, nodes and bestmove changes are fatal."""
import json, statistics, time
from followup import ROOT, SRC, OUT, build, observe, run
normal=build(SRC,"matepv-before","corrhist-mateguard-medium,coach3-king-safety")
candidate=build(SRC,"matepv-after","corrhist-mateguard-matepv,coach3-king-safety")
jobs=(SRC/"reference-inputs/coach2-search-jobs.tsv").read_text()
raw={}
for label,engine in [("before",normal),("after",candidate)]:
    done=run([str(engine["lab"])],input=jobs,text=True,capture_output=True,timeout=1800)
    (OUT/(label+"-37.jsonl")).write_text(done.stdout)
    raw[label]=[json.loads(l) for l in done.stdout.splitlines()]
for a,b in zip(raw["before"],raw["after"],strict=True):
    assert {k:v for k,v in a.items() if k!="pv"}=={k:v for k,v in b.items() if k!="pv"},a["id"]
records=[]
for ks,h in [(True,16),(True,32),(True,64),(False,64)]:
    for depth in range(10,14):
        pair={}
        for n,eng in [("before",normal),("after",candidate)]:
            pair[n]=observe(eng["uci"],depth,h,ks)
            pair[n].pop("stdout")
        for k in ["best","score","kind","nodes","depth","mateClass"]:
            assert pair["before"][k]==pair["after"][k],(ks,h,depth,k)
        assert not pair["before"]["completePv"] or pair["after"]["completePv"],"regressed a complete PV"
        row={"ks":ks,"hashMB":h,"requestedDepth":depth,**pair};records.append(row)
        print("MATEPV_MICRO_ROW "+json.dumps(row),flush=True)
        (OUT/"matepv-micro.json").write_text(json.dumps({"rows":records},indent=2)+"\n")
rep=[]
for i in range(4):
    times={}
    for n,eng in ([("before",normal),("after",candidate)] if i%2==0 else [("after",candidate),("before",normal)]):
        times[n]=observe(eng["uci"],11,16,True)["seconds"]
    rep.append(times)
result={"raw37SearchFieldsIdentical":True,"raw37PvChanges":[a["id"] for a,b in zip(raw["before"],raw["after"]) if a["pv"]!=b["pv"]],
        "target":records,"timingRepeats":rep,"medianTargetTimeChangePercent":statistics.median(100*(r["after"]/r["before"]-1) for r in rep),
        "interpretation":"Fixed-depth correctness/display diagnostic, not a strength result."}
(OUT/"matepv-micro.json").write_text(json.dumps(result,indent=2)+"\n")
print("MATEPV_MICRO "+json.dumps({k:v for k,v in result.items() if k!="target"}),flush=True)
