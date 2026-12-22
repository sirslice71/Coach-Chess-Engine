"""Read-only search diagnostic: frozen-base off parity and single-thread benches.
No games, training, tuning, defaults, tags or releases.
"""
import hashlib,json,os,platform,queue,re,statistics,subprocess,sys,threading,time,urllib.request
from pathlib import Path

ROOT=Path(__file__).resolve().parents[2]
OUT=ROOT/"search-audit-results"
BASE="878c44b6622a3f80d613e663a85ae867334aa40c"
RELEASE_URL="https://github.com/sirslice71/Coach-Chess-Engine/releases/download/v4.0.0/Coach-4.0.0.exe"
EXE_SHA="dcbd2064dc9ef259c52e9c9963a25744b51ccebcb65af52dd8aaef306e06a0ac"
NET_SHA="a7109845c620f5dce797ecf2dc71b2fe0d9403494efaaf23df4a9bf050e43d99"
NAMES=["ImprovingLMR","ImprovingLMRBoth","ImprovingMargins","IIR","ProbCut","MultiCut","PVReductionGuard","QuietPruningGuard"]
MODES={"base":(),"off":(),**{name:(name,) for name in NAMES},"all":tuple(NAMES)}
def published_net():
    # The public release embeds the unencrypted quantised resource. Verify the
    # published EXE SHA and then the exact resource SHA, never guess a new net.
    raw=urllib.request.urlopen(RELEASE_URL,timeout=120).read()
    assert hashlib.sha256(raw).hexdigest()==EXE_SHA,"Published executable changed"
    size=((771*1536+1)*2+10+63)//64*64
    tag=b"CoachQB="+(128).to_bytes(2,"little")
    offset=0;found=[]
    while (offset:=raw.find(tag,offset))>=0:
        start=offset-(771*1536+1)*2
        if start>=0:
            net=raw[start:start+size]
            if hashlib.sha256(net).hexdigest()==NET_SHA:found.append(net)
        offset+=1
    assert len(found)==1,"Exactly one published release net resource expected"
    path=OUT/"release-net.bin";path.write_bytes(found[0]);return path
def build(root,label):
    target=OUT/("target-"+label)
    subprocess.run(["cargo","build","--release","--locked","--bin","coach2-uci","--features","coach4-nnue",
        "--target-dir",str(target)],cwd=root/"coach3",check=True,
        env={**os.environ,"RUSTFLAGS":"-C target-cpu=x86-64-v3"})
    return target/"release"/("coach2-uci"+(".exe" if os.name=="nt" else ""))
class Engine:
    def __init__(self,exe,mode,net):
        self.log=(OUT/(mode+"-"+("nnue" if net else "hce")+".log")).open("a")
        self.proc=subprocess.Popen([str(exe)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=self.log,
            text=True,bufsize=1)
        self.lines=queue.Queue()
        def reader():
            for line in self.proc.stdout:self.lines.put(line.rstrip())
            self.lines.put(None)
        self.thread=threading.Thread(target=reader,daemon=True);self.thread.start()
        self.send("uci");head=self.until("uciok")
        if mode!="base":
            for name in NAMES:
                assert f"option name {name} type check default false" in head
        self.header=head
        self.send("setoption name Hash value 16")
        self.send("setoption name OpeningVariety value false")
        # Fixed depth: clock manager is irrelevant; leave all existing defaults.
        if mode!="base":
            for name in NAMES:
                self.send(f"setoption name {name} value {str(name in MODES[mode]).lower()}")
        if net:
            self.send("setoption name EvalFile value "+str(net));self.send("isready")
            assert any("loaded:" in x for x in self.until("readyok")),"Net was not loaded"
        else:self.send("setoption name EvalFile value none")
        self.send("isready");self.until("readyok")
    def send(self,line):
        self.proc.stdin.write(line+"\n");self.proc.stdin.flush()
    def until(self,prefix):
        result=[]
        while True:
            line=self.lines.get(timeout=600)
            if line is None:raise RuntimeError("Engine exited unexpectedly")
            self.log.write(line+"\n")
            result.append(line)
            if line.startswith(prefix):return result
    def search(self,row):
        self.send("ucinewgame");self.send(row["position"]);self.send("isready");self.until("readyok")
        begin=time.perf_counter_ns();self.send("go depth "+str(row["depth"]));lines=self.until("bestmove ")
        elapsed=(time.perf_counter_ns()-begin)/1e9
        info=next(x for x in reversed(lines) if x.startswith("info depth "))
        score=re.search(r"score (cp -?\d+|mate -?\d+)",info).group(1)
        pv=re.search(r"\bpv (.*)",info)
        answer=dict(bestmove=lines[-1].split()[1],score=score,nodes=int(re.search(r"\bnodes (\d+)",info).group(1)),
            depth=int(re.search(r"\bdepth (\d+)",info).group(1)),pv=pv.group(1).split() if pv else [],
            bound="lower" if "lowerbound" in info else "upper" if "upperbound" in info else "exact")
        import chess
        board=chess.Board(row["fen"]) if row["fen"]!="startpos" else chess.Board()
        for text in row["moves"].split():board.push_uci(text)
        assert answer["bestmove"]=="0000" and not any(board.legal_moves) or chess.Move.from_uci(answer["bestmove"]) in board.legal_moves
        for text in answer["pv"]:
            move=chess.Move.from_uci(text);assert move in board.legal_moves,(row["id"],text);board.push(move)
        return answer,elapsed
    def close(self):
        self.send("quit");self.proc.stdin.close()
        self.proc.wait(timeout=30);assert self.proc.returncode==0
        self.thread.join(timeout=5);self.proc.stdout.close();self.log.close()
def cases():
    rows=[]
    for line in (ROOT/"coach3/reference-inputs/coach2-search-jobs.tsv").read_text().splitlines():
        if line.strip():
            name,fen,moves,depth=line.split("\t")
            pos=("position startpos" if fen=="startpos" else "position fen "+fen)+(" moves "+moves if moves else "")
            rows.append(dict(id=name,fen=fen,moves=moves,depth=int(depth),position=pos))
    assert len(rows)==37
    rc=[dict(r,depth=10) for r in rows]
    import chess
    for item in json.loads((ROOT/".history-rc-fixtures/coach3/reference-inputs/coach31-sts20.json").read_text())["positions"]:
        board,ops=chess.Board.from_epd(item["epd"])
        rc.append(dict(id=ops["id"],fen=board.fen(),moves="",depth=10,position="position fen "+board.fen()))
    assert len(rc)==57
    return rows,rc
def extended_parity(net):
    binaries={}
    suffix=".exe" if os.name=="nt" else ""
    virtual=(ROOT/"coach4/search-audit/uci_virtual.rs").read_text()
    for label,crate in (("base",ROOT/".audit-base/coach3"),("candidate",ROOT/"coach3")):
        target=OUT/("target-"+label)
        env={**os.environ,"RUSTFLAGS":"-C target-cpu=x86-64-v3"}
        subprocess.run(["cargo","build","--release","--locked","--features","coach4-nnue","--bin","coach2-search-lab",
            "--target-dir",str(target)],cwd=crate,env=env,check=True)
        driver=target/"audit-driver";(driver/"src").mkdir(parents=True,exist_ok=True)
        (driver/"Cargo.toml").write_text('[package]\nname="coach4-search-audit-virtual"\nversion="0.1.0"\nedition="2021"\n[dependencies]\ncoach-engine={path='+
            json.dumps(str(crate.resolve()))+', features=["coach4-nnue"]}\n')
        (driver/"src/main.rs").write_text(virtual)
        subprocess.run(["cargo","build","--release","--manifest-path",str(driver/"Cargo.toml"),"--target-dir",str(driver/"target")],env=env,check=True)
        binaries[label]=(target/"release"/("coach2-search-lab"+suffix),driver/"target/release"/("coach4-search-audit-virtual"+suffix))
    result=[]
    for file,args in (("coach2-search-jobs.tsv",[]),("coach2-clock-jobs.tsv",["--clock"]),("coach2-vclock-jobs.tsv",["--vclock"])):
        payload=(ROOT/"coach3/reference-inputs"/file).read_bytes();out=[]
        for label in ("base","candidate"):
            data=subprocess.run([str(binaries[label][0]),*args],input=payload,capture_output=True,check=True,timeout=3600).stdout
            (OUT/(label+"-"+file+".jsonl")).write_bytes(data);out.append(data)
        assert out[0]==out[1],file
        result.append(dict(pack=file,rows=len(out[0].splitlines()),differences=0))
    payload="".join("\t".join([p[0],p[1],p[3]])+"\n" for p in
        [line.split("\t",3) for line in (ROOT/"coach3/reference-inputs/coach2-uci-script.tsv").read_text().splitlines() if line.strip()])
    for label,setup in (("hce","setoption name EvalFile value none"),("nnue-release","setoption name EvalFile value "+str(net))):
        out=[]
        for which in ("base","candidate"):
            env={**os.environ,"COACH4_SETUP":setup}
            data=subprocess.run([str(binaries[which][1])],input=payload.encode(),capture_output=True,check=True,env=env,timeout=3600).stdout
            (OUT/(which+"-uci-"+label+".txt")).write_bytes(data);out.append(data)
        assert out[0]==out[1],label
        result.append(dict(pack="uci327-"+label,rows=len(payload.splitlines()),differences=0))
    return result

def main():
    OUT.mkdir(exist_ok=True)
    ref=build(ROOT/".audit-base","base");new=build(ROOT,"candidate");net=published_net()
    rows,rc=cases();parity=[];raw=[];benches=[]
    # Full native 37 and RC57, both actual NNUE and HCE fallback.
    for net_label,loaded in (("hce",None),("nnue-release",net)):
        a=Engine(ref,"base",loaded);b=Engine(new,"off",loaded)
        assert [x for x in b.header if not x.startswith(tuple("option name "+name+" " for name in NAMES))]==a.header
        try:
            for pack,data in (("search37",rows),("RC57",rc)):
                before=[a.search(r)[0] for r in data];after=[b.search(r)[0] for r in data]
                diffs=[dict(id=r["id"],before=x,after=y) for r,x,y in zip(data,before,after) if x!=y]
                parity.append(dict(net=net_label,pack=pack,rows=len(data),differences=diffs))
                raw.append(dict(net=net_label,mode="base",pack=pack,rows=before))
                raw.append(dict(net=net_label,mode="off",pack=pack,rows=after))
                assert not diffs,parity[-1]
        finally:a.close();b.close()
    # Actual release net; frozen first 10 native-corpus positions at depth10.
    bench=[dict(r,depth=10) for r in rows[:10]]
    engines={mode:Engine(ref if mode=="base" else new,mode,net) for mode in ("base","off")}
    try:
        for engine in engines.values():engine.search(dict(bench[0],depth=8))
        expected={}
        for repeat in range(4):
            modes=["base","off"];modes=modes if repeat%2==0 else list(reversed(modes))
            for mode in modes:
                answers=[];seconds=0
                for row in bench:
                    answer,elapsed=engines[mode].search(row);answers.append(answer);seconds+=elapsed
                nodes=sum(a["nodes"] for a in answers)
                assert nodes==3592857,(mode,"Frozen all-off bench node total changed",nodes)
                if mode in expected:assert expected[mode]==answers,(mode,"Nondeterministic repeated search")
                expected[mode]=answers
                benches.append(dict(mode=mode,repeat=repeat+1,nodes=nodes,seconds=seconds,nps=nodes/seconds))
                print(f"SEARCH_AUDIT_BENCH {mode} repeat={repeat+1} nodes={nodes} seconds={seconds:.6f} nps={nodes/seconds:.0f}",flush=True)
        assert expected["base"]==expected["off"],"Option-off bench differs"
        summary=[]
        for mode in ("base","off"):
            samples=[r for r in benches if r["mode"]==mode]
            summary.append(dict(mode=mode,nodes=samples[0]["nodes"],medianNps=statistics.median(r["nps"] for r in samples),
                minNps=min(r["nps"] for r in samples),maxNps=max(r["nps"] for r in samples),
                medianSeconds=statistics.median(r["seconds"] for r in samples),
                changedMovesVsOff=sum(a["bestmove"]!=b["bestmove"] for a,b in zip(expected[mode],expected["off"]))))
        raw.append(dict(pack="bench10-depth10",rows=expected))
    finally:
        for engine in engines.values():engine.close()
    report=dict(base=BASE,head=os.environ.get("GITHUB_SHA","local"),platform=platform.platform(),
        rust="1.100.1",features="default + coach4-nnue",cpu="x86-64-v3",pgo=False,threads=1,hashMB=16,
        netSHA256=NET_SHA,netSource=RELEASE_URL,releaseExeSHA256=EXE_SHA,
        parity=parity,bench=summary,samples=benches,
        method="First10 frozen search37 rows, depth10, four alternating repeats, warmup. NPS is UCI main nodes / wall seconds for go only (includes pipe/reader overhead; excludes setup). Quiescence leaf nodes are NOT included in the existing UCI node counter. Not an Elo or strength estimate.",
        matchesStarted=0,tuningPerformed=False,defaultsChanged=False)
    (OUT/"raw-search-results.json").write_text(json.dumps(raw,indent=2))
    (OUT/"summary.json").write_text(json.dumps(report,indent=2))
    report["existingComparisons"]=extended_parity(net)
    diagnostics=[]
    for mode in [*NAMES,"all"]:
        engine=Engine(new,mode,net)
        try:
            answers=[engine.search(row)[0] for row in rows]
            diagnostics.append(dict(mode=mode,rows=len(answers),nodes=sum(a["nodes"] for a in answers),answers=answers))
        finally: engine.close()
    report["optionOnDiagnostics"]=diagnostics
    depth11=[]
    for mode in ["off",*NAMES]:
        engine=Engine(new,mode,net)
        try:
            answers=[engine.search(dict(row,depth=11))[0] for row in rows]
            result=dict(mode=mode,requestedDepth=11,rows=len(answers),nodes=sum(a["nodes"] for a in answers),answers=answers)
            depth11.append(result)
            print("SEARCH_AUDIT_DEPTH11 "+json.dumps({k:v for k,v in result.items() if k!="answers"}),flush=True)
        finally: engine.close()
    report["depth11Diagnostics"]=depth11
    (OUT/"depth11.json").write_text(json.dumps(dict(netSHA256=NET_SHA,hashMB=16,threads=1,rows=depth11),indent=2))
    (OUT/"summary.json").write_text(json.dumps(report,indent=2))
    print("SEARCH_AUDIT_REPORT "+json.dumps(report),flush=True)
if __name__=="__main__":main()

