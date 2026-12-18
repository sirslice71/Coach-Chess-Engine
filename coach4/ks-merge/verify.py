"""No games. Fixed-depth fallback and NNUE preservation checks against frozen sources."""
import hashlib,json,os,re,subprocess,sys
from pathlib import Path
ROOT=Path.cwd();OUT=ROOT/"ks-merge-results";OUT.mkdir(exist_ok=True)
def build(folder,features,label):
    target=OUT/("target-"+label)
    subprocess.run(["cargo","build","--release","--locked","--bin","coach2-uci","--no-default-features","--features",features,"--target-dir",str(target.resolve())],cwd=folder,check=True)
    return target/"release/coach2-uci"
def responses(exe,cases,net=None):
    lines=["uci","setoption name Hash value 16","setoption name OpeningVariety value false"]
    if net:lines+=["setoption name EvalFile value "+str(net.resolve())]
    for ident,fen,moves,depth in cases:
        lines+=["ucinewgame","position "+("startpos" if fen=="startpos" else "fen "+fen)+(" moves "+moves if moves else ""),"go depth "+depth]
    out=subprocess.check_output([str(exe.resolve())],input=("\n".join(lines+["quit"])+"\n").encode(),timeout=3600).decode()
    if net:assert "loaded:" in out,"Net not loaded"
    groups=[];infos=[]
    for line in out.splitlines():
        if line.startswith("info depth "):
            infos.append({k:re.search(p,line).group(1) for k,p in [("depth",r"depth (\d+)"),("score",r"score (cp -?\d+|mate -?\d+)"),("nodes",r"nodes (\d+)"),("pv",r"pv (.*)")]})
        if line.startswith("bestmove "):
            groups.append({"bestmove":line.split()[1],"iterations":infos});infos=[]
    assert len(groups)==len(cases),(len(groups),len(cases))
    return groups,out
def main():
    reference=ROOT/".release31/coach3"; original=ROOT/".nnue-base/coach3";candidate=ROOT/"coach3"
    cases=[]
    for l in (reference/"reference-inputs/coach2-search-jobs.tsv").read_text().splitlines():
        if l.strip():
            ident,fen,moves,depth=l.split("\t");cases.append((ident,fen,moves,depth))
    assert len(cases)==37
    search37=cases.copy()
    import chess
    cases=[(i,f,m,"10") for i,f,m,d in cases]
    for row in json.loads((reference/"reference-inputs/coach31-sts20.json").read_text())["positions"]:
        board,ops=chess.Board.from_epd(row["epd"]);cases.append((ops["id"],board.fen(),"","10"))
    assert len(cases)==57
    release=build(reference,"coach3-corrhist,coach3-king-safety","release")
    old=build(original,"coach3-corrhist,coach4-nnue","base")
    new=build(candidate,"coach3-corrhist,coach4-nnue,coach3-king-safety","merged")
    net=OUT/"test-net.bin"
    subprocess.run([sys.executable,"coach4/tools/make_test_net.py",str(net)],check=True)
    reports=[]
    for name,rows in [("search37",search37),("RC57",cases)]:
        for mode,left,right,n in [("fallback",release,new,None),("nnue",old,new,net)]:
            a,rawa=responses(left,rows,n);b,rawb=responses(right,rows,n)
            (OUT/(name+"-"+mode+"-before.log")).write_text(rawa);(OUT/(name+"-"+mode+"-after.log")).write_text(rawb)
            differences=[{"id":row[0],"before":x,"after":y} for row,x,y in zip(rows,a,b) if x!=y]
            reports.append({"pack":name,"mode":mode,"rows":len(rows),"differences":differences})
    summary={"base":"cc79359679b76aed7c1307e8aa41e8b9a93ca65c","release":"8be187e",
      "comparisons":reports,"netSha256":hashlib.sha256(net.read_bytes()).hexdigest(),
      "netPolicy":"Repository hand-made fixture, not Sir's trained net; trained-net rerun remains required if unavailable.",
      "allIdentical":all(not r["differences"] for r in reports),"gamesStarted":0}
    (OUT/"summary.json").write_text(json.dumps(summary,indent=2));print("KS_MERGE "+json.dumps(summary),flush=True)
    assert summary["allIdentical"]
if __name__=="__main__":main()
