"""CI DIAGNOSTIC ONLY: explicitly uses x86-64-v3, unlike generic user launchers.
Frozen-base NNUE implementation equality and descriptive CI speed checks.
No games, training, tuning, defaults or releases. All engines are single-threaded.
"""
import csv,hashlib,json,os,platform,queue,re,statistics,subprocess,threading,time,urllib.request
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
OUT=ROOT/"nnue-simd-results"
BASE="878c44b6622a3f80d613e663a85ae867334aa40c"
RELEASE="https://github.com/sirslice71/Coach-Chess-Engine/releases/download/v4.0.0/Coach-4.0.0.exe"
EXE_SHA="dcbd2064dc9ef259c52e9c9963a25744b51ccebcb65af52dd8aaef306e06a0ac"
NET_SHA="a7109845c620f5dce797ecf2dc71b2fe0d9403494efaaf23df4a9bf050e43d99"
MODES={"base":["coach4-nnue"],"before":["coach4-nnue"],"before-lazy":["coach4-nnue"],
       "forward":["coach4-nnue","coach4-see-reference"],"forward-lazy":["coach4-nnue","coach4-see-reference"],
       "scalar":["coach4-nnue-scalar"],"avx2":["coach4-nnue"],
       "lazy":["coach4-nnue-scalar"],"avx2-lazy":["coach4-nnue"]}
CHECK_MODES={"see-check":["coach4-nnue","coach4-see-verify"]}
ENV={**os.environ,"RUSTFLAGS":"-C target-cpu=x86-64-v3"}
SUFFIX=".exe" if os.name=="nt" else ""
def call(cmd,**kwargs):
    result=subprocess.run(list(map(str,cmd)),capture_output=True,check=False,**kwargs)
    if result.returncode:
        print(result.stdout.decode(errors="replace") if isinstance(result.stdout,bytes) else result.stdout,flush=True)
        print(result.stderr.decode(errors="replace") if isinstance(result.stderr,bytes) else result.stderr,flush=True)
        raise RuntimeError(f"Command failed ({result.returncode}): {cmd}")
    return result
def net_file():
    data=urllib.request.urlopen(RELEASE,timeout=120).read()
    assert hashlib.sha256(data).hexdigest()==EXE_SHA,"Published executable changed"
    size=((771*1536+1)*2+10+63)//64*64
    tag=b"CoachQB="+(128).to_bytes(2,"little")
    found=[];offset=0
    while (offset:=data.find(tag,offset))>=0:
        start=offset-(771*1536+1)*2
        if start>=0:
            net=data[start:start+size]
            if hashlib.sha256(net).hexdigest()==NET_SHA:found.append(net)
        offset+=1
    assert len(found)==1
    path=OUT/"release-net.bin";path.write_bytes(found[0]);return path
def fields(path):
    with path.open(newline="",encoding="utf-8") as f:
        return [r for r in csv.reader(f,delimiter="\t",quoting=csv.QUOTE_NONE) if r]
def cases():
    import chess
    search=[]
    for name,fen,moves,depth in fields(ROOT/"coach3/reference-inputs/coach2-search-jobs.tsv"):
        search.append(dict(id=name,fen=fen,moves=moves,depth=int(depth),
            position=("position startpos" if fen=="startpos" else "position fen "+fen)+(" moves "+moves if moves else "")))
    assert len(search)==37
    rc=[dict(r,depth=10) for r in search]
    for item in json.loads((ROOT/".simd-rc-fixtures/coach3/reference-inputs/coach31-sts20.json").read_text())["positions"]:
        board,ops=chess.Board.from_epd(item["epd"])
        rc.append(dict(id=ops["id"],fen=board.fen(),moves="",depth=10,position="position fen "+board.fen()))
    assert len(rc)==57
    frozen=ROOT/".simd-base/coach4/trainer/windows/check-fens.txt"
    evals=[dict(id=f"nnue-fen-{i}",fen=f,moves="") for i,f in enumerate(frozen.read_text().splitlines()) if f and not f.startswith("#")]
    evals += [dict(r,id="search-"+r["id"]) for r in search]
    evals += [dict(r,id="rc-"+r["id"]) for r in rc]
    assert len(evals)==116
    return search,rc,evals,frozen
def build(mode):
    if mode in ("lazy","avx2-lazy"):
        return BUILT["scalar" if mode=="lazy" else "avx2"]
    if mode=="before-lazy":return BUILT["before"]
    if mode=="forward-lazy":return BUILT["forward"]
    active_features=(MODES|CHECK_MODES)[mode]
    crate=ROOT/(".simd-base/coach3" if mode=="base" else ".simd-before/coach3" if mode=="before" else "coach3")
    target=OUT/("target-"+mode)
    call(["cargo","build","--release","--locked","--manifest-path",crate/"Cargo.toml",
        "--features",",".join(active_features),"--bin","coach2-uci","--bin","coach2-search-lab",
        "--bin","coach4-nnue-check","--target-dir",target],env=ENV,timeout=1200)
    # One generated bridge uses the same pinned lab source and public APIs for
    # every build. Only two net-attachment hooks are added, never engine edits.
    driver=target/"proof-driver";(driver/"src").mkdir(parents=True,exist_ok=True)
    dep="{path="+json.dumps(str(crate.resolve()))+",features="+json.dumps(active_features)+"}"
    (driver/"Cargo.toml").write_text('[package]\nname="coach4-simd-proof"\nversion="0.1.0"\nedition="2021"\n'
        '[features]\nimplementation=[]\nlazy=[]\n[dependencies]\ncoach-engine='+dep+
        '\n[[bin]]\nname="proof"\npath="src/proof.rs"\n[[bin]]\nname="lab"\npath="src/lab.rs"\n')
    (driver/"src/proof.rs").write_text((ROOT/"coach4/nnue-simd/driver.rs").read_text())
    lab=(ROOT/".simd-base/coach3/src/bin/coach2-search-lab.rs").read_text()
    a="let mut search = Search::new(pos, DEFAULT_HASH_MB);"
    b="let mut session = UciSession::new(hash_mb);"
    assert lab.count(a)==1 and lab.count(b)==1
    hook='if let Ok(path)=std::env::var("COACH4_NET") { if !path.is_empty() { search.set_network(Some(std::sync::Arc::new(coach_engine::nnue::Network::load(&path).unwrap()))); } }'
    hook+='\n#[cfg(feature="implementation")] search.set_nnue_lazy(std::env::var("COACH4_LAZY").as_deref()==Ok("true"));'
    lab=lab.replace(a,a+"\n"+hook)
    hook='if let Ok(path)=std::env::var("COACH4_NET") { if !path.is_empty() { session.handle_line(&format!("setoption name EvalFile value {path}")); } }'
    hook+='\n#[cfg(feature="implementation")] session.handle_line(&format!("setoption name NNUELazy value {}",std::env::var("COACH4_LAZY").as_deref()==Ok("true")));'
    (driver/"src/lab.rs").write_text(lab.replace(b,b+"\n"+hook))
    features=[] if mode=="base" else ["implementation"]
    cmd=["cargo","build","--release","--manifest-path",driver/"Cargo.toml","--target-dir",target]
    if features:cmd+=["--features",",".join(features)]
    call(cmd,env=ENV,timeout=1200)
    release=target/"release"
    return {name:release/(name+SUFFIX) for name in ("coach2-uci","coach2-search-lab","coach4-nnue-check","proof","lab")}

class Engine:
    def __init__(self,exe,mode,net):
        self.log=(OUT/(mode+"-"+("nnue" if net else "hce")+"-uci.log")).open("a")
        self.p=subprocess.Popen([str(exe)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=self.log,text=True,bufsize=1)
        self.lines=queue.Queue()
        def read():
            for line in self.p.stdout:self.lines.put(line.rstrip())
            self.lines.put(None)
        self.reader=threading.Thread(target=read,daemon=True);self.reader.start()
        self.send("uci");self.header=self.until("uciok")
        self.header=[l for l in self.header if l!="option name NNUELazy type check default false"]
        if mode!="base":self.send("setoption name NNUELazy value "+str("lazy" in mode).lower())
        self.send("setoption name Hash value 16")
        self.send("setoption name OpeningVariety value false")
        if net:
            self.send("setoption name EvalFile value "+str(net));self.send("isready")
            assert any("loaded:" in line for line in self.until("readyok"))
        else:self.send("setoption name EvalFile value none")
        self.send("isready");self.until("readyok")
    def send(self,line):
        self.p.stdin.write(line+"\n");self.p.stdin.flush()
    def until(self,prefix):
        lines=[]
        while True:
            line=self.lines.get(timeout=600)
            if line is None:raise RuntimeError("Unexpected engine exit")
            lines.append(line);self.log.write(line+"\n")
            if line.startswith(prefix):return lines
    def search(self,row,movetime=None):
        self.send("ucinewgame");self.send(row["position"]);self.send("isready");self.until("readyok")
        self.send("setoption name Telemetry value "+("true" if movetime else "false"))
        begin=time.perf_counter_ns()
        self.send(f"go movetime {movetime}" if movetime else f"go depth {row['depth']}")
        lines=self.until("bestmove ");seconds=(time.perf_counter_ns()-begin)/1e9
        info=next(line for line in reversed(lines) if line.startswith("info depth "))
        answer=dict(bestmove=lines[-1].split()[1],score=re.search(r"score (cp -?\d+|mate -?\d+)",info).group(1),
            nodes=int(re.search(r"\bnodes (\d+)",info).group(1)),depth=int(re.search(r"\bdepth (\d+)",info).group(1)),
            pv=(re.search(r"\bpv (.*)",info).group(1).split() if " pv " in info else []),
            bound="lower" if "lowerbound" in info else "upper" if "upperbound" in info else "exact")
        import chess
        board=chess.Board() if row["fen"]=="startpos" else chess.Board(row["fen"])
        for move in row["moves"].split():board.push_uci(move)
        if answer["bestmove"]=="0000":assert not any(board.legal_moves)
        else:assert chess.Move.from_uci(answer["bestmove"]) in board.legal_moves
        for text in answer["pv"]:
            move=chess.Move.from_uci(text);assert move in board.legal_moves,(row["id"],text);board.push(move)
        if movetime:answer["telemetry"]=[l for l in lines if l.startswith("info string")]
        return answer,seconds
    def close(self):
        if self.p.poll() is None:self.send("quit");self.p.stdin.close()
        self.p.wait(timeout=30);self.reader.join(timeout=5)
        self.p.stdout.close();self.log.close()
        assert self.p.returncode==0

def deterministic(bins,net,search,rc,evals,frozen):
    checks=[];outputs={};implementations={}
    payload="".join("\t".join((r["id"],r["fen"],r["moves"]))+"\n" for r in evals).encode()
    for mode,exe in bins.items():
        r=call([exe["proof"],"--evals"],input=payload,env={**ENV,"COACH4_NET":str(net),"COACH4_LAZY":str("lazy" in mode).lower()},timeout=600)
        outputs[mode]=r.stdout;(OUT/(mode+"-frozen-evals.tsv")).write_bytes(r.stdout)
        meta=r.stderr.decode().strip();implementations[mode]=meta;print(mode+" "+meta,flush=True)
        if mode in ("avx2","avx2-lazy"):assert "backend=avx2" in meta,"CI host must support AVX2"
        if mode in ("scalar","lazy"):assert "backend=scalar" in meta
        if mode!="base":assert r.stdout==outputs["base"],mode+" eval/accumulator mismatch"
    checks.append(dict(pack="frozen22+search37+RC57-evals",rows=len(evals),differences=0))
    # Existing make/undo oracle on deterministic legal walks, not played matches.
    before=None
    for mode,exe in bins.items():
        r=call([exe["coach4-nnue-check"],net,frozen,"--plies","40","--walks","2","--seed","12345",*(["--lazy"] if "lazy" in mode else [])],env=ENV,timeout=900)
        (OUT/(mode+"-make-undo.tsv")).write_bytes(r.stdout)
        (OUT/(mode+"-make-undo.log")).write_bytes(r.stderr)
        if before is None:before=r.stdout
        else:assert r.stdout==before,mode+" make/undo mismatch"
    checks.append(dict(pack="frozen22-make-undo-walks",sampledRows=len(before.splitlines()),differences=0))
    raw=[]
    for label,loaded in (("hce",None),("nnue",net)):
        reference=None
        for mode,exe in bins.items():
            engine=Engine(exe["coach2-uci"],mode,loaded)
            try:
                got={pack:[engine.search(row)[0] for row in rows] for pack,rows in (("search37",search),("RC57",rc))}
                header=engine.header
            finally:engine.close()
            raw.append(dict(net=label,mode=mode,rows=got))
            if reference is None:reference=got;expected_header=header
            else:assert got==reference and header==expected_header,(label,mode,"search or UCI advertisement mismatch")
        checks.extend(dict(pack=pack+"-"+label,rows=len(rows),differences=0) for pack,rows in (("search37",search),("RC57",rc)))
    (OUT/"fixed-search.json").write_text(json.dumps(raw,indent=2))
    # Toggle a live stack within one process, without clearing caches, and
    # compare the next search against an untouched process with the same history.
    for mode in ("scalar","avx2"):
        toggled=Engine(bins[mode]["coach2-uci"],mode,net)
        control=Engine(bins[mode]["coach2-uci"],mode,net)
        try:
            for lazy in (True,False,True,False):
                toggled.send("setoption name NNUELazy value "+str(lazy).lower())
                for row in search[:3]:
                    assert toggled.search(row)[0]==control.search(row)[0],(mode,lazy,"live toggle")
        finally:
            toggled.close();control.close()
    checks.append(dict(pack="same-executable-runtime-toggles",rows=24,differences=0))
    jobs=ROOT/"coach3/reference-inputs"
    # Validate the adapter's no-net output against the original native lab first.
    for file,args in (("coach2-search-jobs.tsv",[]),("coach2-clock-jobs.tsv",["--clock"]),("coach2-vclock-jobs.tsv",["--vclock"])):
        payload=(jobs/file).read_bytes()
        original=call([bins["base"]["coach2-search-lab"],*args],input=payload,env={**ENV,"COACH4_NET":""},timeout=1800).stdout
        for label,loaded in (("hce",""),("nnue",str(net))):
            reference=None
            for mode,exe in bins.items():
                r=call([exe["lab"],*args],input=payload,env={**ENV,"COACH4_NET":loaded,"COACH4_LAZY":str("lazy" in mode).lower()},timeout=1800).stdout
                (OUT/(mode+"-"+label+"-"+file+".jsonl")).write_bytes(r)
                if reference is None:reference=r
                else:assert r==reference,(file,label,mode)
                if label=="hce":assert r==original,(file,mode,"adapter differs from frozen original")
            checks.append(dict(pack=file+"-"+label,rows=len(reference.splitlines()),differences=0))
    payload="".join("\t".join((r[0],r[1],r[3]))+"\n" for r in fields(jobs/"coach2-uci-script.tsv")).encode()
    for label,loaded in (("hce",""),("nnue",str(net))):
        reference=None
        for mode,exe in bins.items():
            r=call([exe["proof"]],input=payload,env={**ENV,"COACH4_NET":loaded,"COACH4_LAZY":str("lazy" in mode).lower()},timeout=1800).stdout
            (OUT/(mode+"-uci327-"+label+".txt")).write_bytes(r)
            if reference is None:reference=r
            else:assert r==reference,(label,mode,"UCI replay mismatch")
        checks.append(dict(pack="uci327-"+label,rows=len(payload.splitlines()),differences=0))
    return checks,implementations

def speed(bins,net,search):
    bench=[dict(row,depth=10) for row in search[:10]]
    engines={mode:Engine(exe["coach2-uci"],mode,net) for mode,exe in bins.items()}
    rows=[];expected=None
    try:
        for engine in engines.values():engine.search(dict(search[0],depth=8))
        for repeat in range(4):
            modes=list(bins);modes=modes if repeat%2==0 else list(reversed(modes))
            for mode in modes:
                answers=[];seconds=0
                for case in bench:
                    answer,elapsed=engines[mode].search(case);answers.append(answer);seconds+=elapsed
                if expected is None:expected=answers
                else:assert answers==expected,(mode,"bench node/score/move/PV drift")
                nodes=sum(a["nodes"] for a in answers)
                assert nodes==3592857,(mode,nodes,"frozen bench changed")
                rows.append(dict(kind="bench10-depth10",mode=mode,repeat=repeat+1,nodes=nodes,seconds=seconds,nps=nodes/seconds))
                print("SIMD_BENCH "+json.dumps(rows[-1]),flush=True)
        for repeat in range(3):
            modes=["before","before-lazy","forward","forward-lazy","avx2","avx2-lazy"]
            if repeat%2:modes.reverse()
            for mode in modes:
                answer,seconds=engines[mode].search(search[0],10000)
                row=dict(kind="startpos-movetime10000",mode=mode,repeat=repeat+1,seconds=seconds,nps=answer["nodes"]/seconds,**answer)
                rows.append(row);print("SIMD_MOVETIME "+json.dumps(row),flush=True)
    finally:
        for engine in engines.values():engine.close()
    summaries=[]
    for kind in ("bench10-depth10","startpos-movetime10000"):
        for mode in bins:
            selected=[r for r in rows if r["kind"]==kind and r["mode"]==mode]
            if selected:summaries.append(dict(kind=kind,mode=mode,
                nodes=selected[0]["nodes"] if kind.startswith("bench") else [r["nodes"] for r in selected],
                medianNps=statistics.median(r["nps"] for r in selected),
                medianSeconds=statistics.median(r["seconds"] for r in selected),
                npsRange=[min(r["nps"] for r in selected),max(r["nps"] for r in selected)]))
    return rows,summaries

def main():
    OUT.mkdir(exist_ok=True)
    net=net_file();search,rc,evals,frozen=cases()
    bins={}
    for mode in MODES:
        bins[mode]=build(mode);BUILT[mode]=bins[mode]
    assert bins["avx2"]==bins["avx2-lazy"] and bins["scalar"]==bins["lazy"]
    checks,implementations=deterministic(bins,net,search,rc,evals,frozen)
    (OUT/"parity.json").write_text(json.dumps(dict(checks=checks,implementations=implementations),indent=2))
    samples,table=speed(bins,net,search)
    if os.name=="nt":
        cpu=call(["powershell","-NoProfile","-Command","(Get-CimInstance Win32_Processor|Select-Object Name,NumberOfCores,NumberOfLogicalProcessors|ConvertTo-Json -Compress)"],text=True).stdout.strip()
    else:cpu=call(["lscpu","-J"],text=True).stdout
    report=dict(base=BASE,head=os.environ.get("GITHUB_SHA","local"),platform=platform.platform(),cpu=cpu,
        rust=call(["rustc","-vV"],text=True).stdout,flags=ENV["RUSTFLAGS"],pgo=False,threads=1,hashMB=16,
        netSHA256=NET_SHA,netSource=RELEASE,exeSourceSHA256=EXE_SHA,
        frozenFensSource="878c44b:coach4/trainer/windows/check-fens.txt",frozenFensSHA256=hashlib.sha256(frozen.read_bytes()).hexdigest(),
        implementations=implementations,checks=checks,speed=table,samples=samples,
        method="Same release flags, 1 thread, Hash16, fixed release net, OpeningVariety off. Bench is first10 frozen search37 rows at requested depth10, four alternating repeats; nodes include the existing main-search counter, not qsearch leaf nodes. Startpos go movetime10000: three alternating repeats, actual wall duration includes UCI transport; default overhead/stop rules are unchanged. Scalar backend preserves the original Rust loops, which LLVM may auto-vectorize. Descriptive CI timings, not confidence intervals or Elo.",
        gamesStarted=0,trainingStarted=False,lazyDefault=False)
    comparison=[]
    for kind in ("bench10-depth10","startpos-movetime10000"):
        for suffix in ("","-lazy"):
            stages=[next(r for r in table if r["kind"]==kind and r["mode"]==stage+suffix)
                    for stage in ("before","forward","avx2")]
            comparison.append(dict(kind=kind,lazy=bool(suffix),
                beforeCommit="06ee4c7cc4b91e3ac2a0052c3c17d15024f27090",
                stages=[dict(mode=s["mode"],medianNps=s["medianNps"],npsRange=s["npsRange"]) for s in stages],
                forwardChangePercent=100*(stages[1]["medianNps"]/stages[0]["medianNps"]-1),
                seeChangePercent=100*(stages[2]["medianNps"]/stages[1]["medianNps"]-1)))
    report["forwardAndSeeBeforeAfter"]=comparison
    (OUT/"summary.json").write_text(json.dumps(report,indent=2))
    print("FORWARD_SEE_SPEED "+json.dumps(comparison),flush=True)
    print("SIMD_REPORT "+json.dumps(report),flush=True)
BUILT={}

def see_check():
    OUT.mkdir(exist_ok=True)
    net=net_file();search,rc,_,_=cases()
    binary=build("see-check")["coach2-uci"]
    before_binary=build("before")["coach2-uci"]
    rows=[]
    for mode in ("see-check","see-check-lazy"):
        for label,loaded in (("hce",None),("nnue",net)):
            engine=Engine(binary,mode,loaded)
            baseline=Engine(before_binary,"before-lazy" if "lazy" in mode else "before",loaded)
            try:
                engine.send("seecheck reset");engine.until("info string seecheck ")
                for pack,cases_ in (("search37",search),("RC57",rc)):
                    for row in cases_:
                        actual=engine.search(row)[0]
                        expected=baseline.search(row)[0]
                        assert actual==expected,(mode,label,pack,row["id"],"SEE comparison search drift")
                engine.send("seecheck")
                counts=engine.until("info string seecheck ")[-1]
                exact=int(re.search(r"exact (\d+)",counts).group(1))
                threshold=int(re.search(r"threshold (\d+)",counts).group(1))
                assert exact>0 and threshold>0
                rows.append(dict(mode=mode,net=label,positions=94,exactCalls=exact,thresholdCalls=threshold,differences=0))
            finally:engine.close();baseline.close()
    report=dict(head=os.environ.get("GITHUB_SHA"),rows=rows,gamesStarted=0)
    (OUT/"see-oracle.json").write_text(json.dumps(report,indent=2))
    print("SEE_ORACLE "+json.dumps(report),flush=True)

if __name__=="__main__":
    import sys
    if "--see-check" in sys.argv:
        see_check()
    else:main()
