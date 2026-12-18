"""Frozen before/after diagnostics. No games or tuning loop."""
import argparse, hashlib, json, subprocess, time, statistics, re
from pathlib import Path
from collections import Counter
import chess
from mate_method import measure, compare
ROOT=Path.cwd(); HERE=Path(__file__).resolve().parent
OUT=ROOT/"pvdelay-results"; OUT.mkdir(exist_ok=True)
FEATURES={"off":"coach2-search,coach3-king-safety",
          "pawn":"coach3-corrhist,coach3-king-safety",
          "g2":"corrhist-mateguard-medium,coach3-king-safety",
          "candidate":"corrhist-mateguard-matepv,coach3-king-safety"}
def dump(p,v): p.write_text(json.dumps(v,indent=2)+"\n")
def run(args,**kw): return subprocess.run(args,check=True,**kw)
def exe(label,kind="lab"): return ROOT/"pvdelay-binaries"/(label+"-"+kind)
def rows37():
    return [r.split("\t") for r in (ROOT/"coach3/reference-inputs/coach2-search-jobs.tsv").read_text().splitlines() if r.strip()]
def boardof(fields):
    b=chess.Board() if fields[1]=="startpos" else chess.Board(fields[1])
    for m in fields[2].split(): b.push_uci(m)
    return b
def replay(b,pv):
    b=b.copy(); past=False
    for m in pv:
        past |= b.is_game_over(claim_draw=False) or b.is_fifty_moves() or b.is_repetition(3)
        b.push_uci(m)
    return b.is_checkmate() and not past
def build():
    import shutil
    dest=ROOT/"pvdelay-binaries";dest.mkdir()
    for label,features in FEATURES.items():
        target=ROOT/(".diag-"+label)
        run(["cargo","build","--release","--locked","--no-default-features","--features",features,
             "--bin","coach2-search-lab","--bin","coach2-uci","--target-dir",str(target)],cwd=ROOT/"coach3")
        for kind,binary in [("lab","coach2-search-lab"),("uci","coach2-uci")]:
            shutil.copy2(target/"release"/binary,exe(label,kind))
    dump(dest/"build.json",{"source":run(["git","rev-parse","HEAD"],capture_output=True,text=True).stdout.strip(),"features":FEATURES})
def executable():
    for p in (ROOT/"pvdelay-binaries").iterdir():
        if p.suffix!=".json":p.chmod(0o755)
def one37(fields,label,depth):
    b=boardof(fields)
    position="position "+("startpos" if fields[1]=="startpos" else "fen "+fields[1])
    if fields[2]:position+=" moves "+fields[2]
    commands=["uci","setoption name Hash value 64","setoption name OpeningVariety value false",
              "ucinewgame","setoption name Clear Hash value true",position,"go depth "+str(depth),"quit"]
    start=time.perf_counter()
    done=run([str(exe(label,"uci"))],input="\n".join(commands)+"\n",text=True,capture_output=True,timeout=300)
    seconds=time.perf_counter()-start
    info=[s for s in done.stdout.splitlines() if s.startswith("info depth ")][-1]
    m=re.fullmatch(r"info depth (\d+) score (cp|mate) (-?\d+)(?: (?:lowerbound|upperbound))? nodes (\d+)(?: pv (.*))?",info)
    assert m,info
    best=[s.split()[1] for s in done.stdout.splitlines() if s.startswith("bestmove ")][-1]
    assert best=="0000" or chess.Move.from_uci(best) in b.legal_moves
    pv=(m[5] or "").split()
    return {"requestedDepth":depth,"depth":int(m[1]),"kind":m[2],"score":int(m[3]),"nodes":int(m[4]),"pv":pv,"best":best,
            "mateClass":m[2]=="mate","completePv":replay(b,pv),"seconds":seconds}
def corpus(index):
    executable(); result=[]
    for i,fields in enumerate(rows37()):
        if i%4!=index:continue
        item={"id":fields[0],"fen":boardof(fields).fen(),"variants":{}}
        for label in FEATURES:
            values=[one37(fields,label,d) for d in range(1,13)]
            item["variants"][label]={"rows":values,
              "firstMateDepth":next((r["requestedDepth"] for r in values if r["mateClass"]),None),
              "firstCompletePvDepth":next((r["requestedDepth"] for r in values if r["completePv"]),None),
              "seconds":sum(r["seconds"] for r in values)}
        result.append(item);dump(OUT/("corpus-%d.json"%index),result)
        print("PVDELAY37 "+json.dumps({"id":item["id"],"variants":{k:{a:b for a,b in v.items() if a!="rows"} for k,v in item["variants"].items()}}),flush=True)
def mates(index):
    executable()
    path=HERE/"fixtures.json"
    assert hashlib.sha256(path.read_bytes()).hexdigest()=="54dd3dad180fd4e955a60e3c913d12845b664285d9be04a6a077e1afe36730b8"
    result=[]
    for i,fixture in enumerate(json.loads(path.read_text())["fixtures"]):
        if i%10!=index:continue
        item={"id":fixture["id"],"fen":fixture["fen"],"variants":{n:measure(exe(n),fixture,300) for n in FEATURES}}
        result.append(item);dump(OUT/("mates-%d.json"%index),result)
        print("PVDELAY100 "+json.dumps({"id":item["id"],"variants":{n:{k:v for k,v in x.items() if k!="rows"} for n,x in item["variants"].items()}}),flush=True)
def target():
    executable();fields=next(r for r in rows37() if r[0]=="hist-g11_9")
    records={n:[one37(fields,n,d) for d in range(1,17)] for n in FEATURES}
    repeats=[]
    for i in range(4):
        times={}
        for n in (["g2","candidate"] if i%2==0 else ["candidate","g2"]):
            times[n]=one37(fields,n,13)
        repeats.append(times)
    result={"id":fields[0],"fen":boardof(fields).fen(),"variants":records,"repeats":repeats,
      "medianTimeChangePercent":statistics.median(100*(r["candidate"]["seconds"]/r["g2"]["seconds"]-1) for r in repeats)}
    dump(OUT/"target.json",result);print("PVDELAY_TARGET "+json.dumps(result),flush=True)
def aggregate():
    mates=[r for p in OUT.glob("mates-*.json") for r in json.loads(p.read_text())]
    corpus=[r for p in OUT.glob("corpus-*.json") for r in json.loads(p.read_text())]
    assert len(mates)==100 and len(corpus)==37
    assert len({r["id"] for r in mates})==100 and len({r["id"] for r in corpus})==37
    incomplete=[(r["id"],n) for r in mates for n,x in r["variants"].items() if not x["completeMeasurement"]]
    counts={}
    for name,items in [("mates100",mates),("corpus37",corpus)]:
        counts[name]={}
        for name2,label,base in [("pawnVsOff","pawn","off"),("g2VsOff","g2","off"),("candidateVsOff","candidate","off"),("candidateVsG2","candidate","g2")]:
            counts[name][name2]={metric:dict(Counter(compare(r["variants"][base][metric],r["variants"][label][metric]) for r in items))
                                for metric in ["firstMateDepth","firstCompletePvDepth"]}
        totals={n:sum(sum(v.get("seconds",0) for v in r["variants"][n]["rows"]) for r in items) for n in FEATURES}
        counts[name]["seconds"]=totals
        counts[name]["candidateTimeChangePercent"]=100*(totals["candidate"]/totals["g2"]-1)
        for r in items:
            if any(r["variants"]["candidate"][k]!=r["variants"]["g2"][k] for k in ["firstMateDepth","firstCompletePvDepth"]):
                print("PVDELAY_CHANGED "+json.dumps({"corpus":name,"id":r["id"],"variants":{n:{k:v for k,v in x.items() if k!="rows"} for n,x in r["variants"].items()}}),flush=True)
    invariant = {"mateRowsCompared": 0, "uciRowsCompared": 0, "differentSearchFields": [], "newCompletePvDelays": []}
    for item in mates:
        before, after = item["variants"]["g2"], item["variants"]["candidate"]
        for a, b in zip(before["rows"], after["rows"]):
            keys = ["requestedDepth", "best", "score", "depth", "nodes", "leafNodes", "cutoffs", "stop", "stats"]
            assert all(a[k] == b[k] for k in keys), (item["id"], "PV-only changed search", a, b)
            invariant["mateRowsCompared"] += 1
        if before["firstCompletePvDepth"] is not None:
            assert after["firstCompletePvDepth"] is not None and after["firstCompletePvDepth"] <= before["firstCompletePvDepth"], item["id"]
    for item in corpus:
        before, after = item["variants"]["g2"], item["variants"]["candidate"]
        for a, b in zip(before["rows"], after["rows"], strict=True):
            keys = ["requestedDepth", "best", "score", "kind", "nodes", "depth", "mateClass"]
            assert all(a[k] == b[k] for k in keys), (item["id"], "PV-only changed UCI search", a, b)
            assert not a["completePv"] or b["completePv"], (item["id"], "lost complete PV")
            invariant["uciRowsCompared"] += 1
    result={"pvOnlyInvariant":invariant,"counts":counts,"incomplete":incomplete,"timingWarning":"One sequential paired corpus timing including process startup and search-to-event work; descriptive and scheduling-sensitive, not a speed confidence interval.","mateFixturesSha256":hashlib.sha256((HERE/"fixtures.json").read_bytes()).hexdigest()}
    dump(OUT/"summary.json",result)
    dump(OUT/"all-mates.json",mates);dump(OUT/"all-corpus37.json",corpus)
    print("PVDELAY_SUMMARY "+json.dumps(result),flush=True)
    assert not incomplete,"Timeouts/errors are incomplete, not missing mates"
if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("mode");p.add_argument("--index",type=int);a=p.parse_args()
    {"build":build,"corpus":lambda:corpus(a.index),"mates":lambda:mates(a.index),"target":target,"aggregate":aggregate}[a.mode]()
