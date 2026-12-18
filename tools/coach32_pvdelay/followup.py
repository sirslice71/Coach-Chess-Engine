"""Unchanged-source continuation: original Muse setup, clock/hash context and first correction divergence."""
import argparse, hashlib, json, os, re, shutil, subprocess, time
from pathlib import Path
import chess
ROOT=Path.cwd(); SRC=ROOT/"coach3"; OUT=ROOT/"pvdelay-followup"; OUT.mkdir(exist_ok=True)
def run(args,**kw): return subprocess.run(args,check=True,**kw)
def dump(path,value): path.write_text(json.dumps(value,indent=2)+"\n")
def fields():
    return next(l.split("\t") for l in (SRC/"reference-inputs/coach2-search-jobs.tsv").read_text().splitlines() if l.startswith("hist-g11_9\t"))
def board():
    f=fields();b=chess.Board() if f[1]=="startpos" else chess.Board(f[1])
    for m in f[2].split():b.push_uci(m)
    return b
def position():
    f=fields()
    return ("position startpos" if f[1]=="startpos" else "position fen "+f[1])+(" moves "+f[2] if f[2] else "")
def observe(exe,depth,hash_mb,ks=None):
    cmd=["uci","setoption name Hash value "+str(hash_mb),"setoption name OpeningVariety value false"]
    if ks is not None:cmd.append("setoption name KingSafety value "+str(ks).lower())
    cmd+=["ucinewgame","setoption name Clear Hash value true",position(),"go depth "+str(depth),"quit"]
    t=time.perf_counter()
    done=run([str(exe)],input="\n".join(cmd)+"\n",text=True,capture_output=True,timeout=300)
    elapsed=time.perf_counter()-t
    line=next(l for l in reversed(done.stdout.splitlines()) if l.startswith("info depth "))
    m=re.fullmatch(r"info depth (\d+) score (cp|mate) (-?\d+)(?: (?:lowerbound|upperbound))? nodes (\d+)(?: pv (.*))?",line)
    assert m,line
    pv=(m[5] or "").split();b=board();past=False
    for move in pv:
        past |= b.is_game_over(claim_draw=False) or b.is_fifty_moves() or b.is_repetition(3)
        b.push_uci(move)
    best=next(l.split()[1] for l in done.stdout.splitlines() if l.startswith("bestmove "))
    assert chess.Move.from_uci(best) in board().legal_moves
    mate=m[2]=="mate"
    expected=(board().turn if int(m[3])>0 else not board().turn) if mate else None
    winner=not b.turn if b.is_checkmate() else None
    return {"requestedDepth":depth,"depth":int(m[1]),"kind":m[2],"score":int(m[3]),"nodes":int(m[4]),
            "best":best,"pv":pv,"mateClass":mate,"completePv":b.is_checkmate() and not past,
            "matePvAgreesWithScore":mate and winner==expected and not past,
            "seconds":elapsed,"stdout":done.stdout}
def build(crate,label,features):
    dest=ROOT/(".followup-build-"+label)
    run(["cargo","build","--release","--locked","--no-default-features","--features",features,
         "--bin","coach2-search-lab","--bin","coach2-uci","--target-dir",str(dest)],cwd=crate)
    return {"lab":dest/"release/coach2-search-lab","uci":dest/"release/coach2-uci"}
def diagnostic():
    engines={}
    engines["original-pawn"]=build(ROOT/".original"/"coach3","original-pawn","coach3-corrhist")
    engines["original-g2"]=build(ROOT/".original"/"coach3","original-g2","corrhist-mateguard-medium")
    engines["current-pawn"]=build(SRC,"current-pawn","coach3-corrhist,coach3-king-safety")
    engines["current-g2"]=build(SRC,"current-g2","corrhist-mateguard-medium,coach3-king-safety")
    result={"source":run(["git","rev-parse","HEAD"],capture_output=True,text=True).stdout.strip(),
            "originalCommit":run(["git","rev-parse","HEAD"],cwd=ROOT/".original",capture_output=True,text=True).stdout.strip(),
            "fen":board().fen(),"original":[],"matrix":[]}
    for depth in range(1,14):
        for label in ["original-pawn","original-g2"]:
            row=observe(engines[label]["uci"],depth,64)
            result["original"].append({"engine":label,**row})
            # Same runtime with KS disabled must agree with the pinned original.
            current="current-"+label.split("-")[1]
            same=observe(engines[current]["uci"],depth,64,False)
            compare=lambda x:{k:v for k,v in x.items() if k not in ["seconds","stdout"]}
            assert compare(row)==compare(same),("original/current",label,depth,row,same)
        dump(OUT/"source-and-context.json",result)
    print("ORIGINAL_REPRO "+json.dumps([{k:v for k,v in r.items() if k!="stdout"} for r in result["original"]]),flush=True)
    for ks in [False,True]:
        for hash_mb in [16,32,64]:
            for depth in range(1,14):
                for label in ["current-pawn","current-g2"]:
                    row=observe(engines[label]["uci"],depth,hash_mb,ks)
                    result["matrix"].append({"engine":label,"ks":ks,"hashMB":hash_mb,**row})
                dump(OUT/"source-and-context.json",result)
            rows=[r for r in result["matrix"] if r["ks"]==ks and r["hashMB"]==hash_mb]
            print("CONTEXT_MATRIX "+json.dumps([{k:v for k,v in r.items() if k!="stdout"} for r in rows]),flush=True)
    # Instrument only disposable diagnostic copies; engine source in Git stays unchanged.
    traces={}
    for kind in ["pawn","g2"]:
        copy=ROOT/(".trace-followup-"+kind)
        shutil.copytree(SRC,copy,ignore=shutil.ignore_patterns("target"))
        path=copy/"src/coach2_search/search.rs";text=path.read_text()
        text=text.replace('static_eval = Some(self.corrected(raw));','static_eval = Some(self.corrected_trace(raw, "negamax", alpha, beta));')
        text=text.replace('let stand_pat = self.corrected(raw);','let stand_pat = self.corrected_trace(raw, "qsearch", alpha, beta);')
        hook=r'''
    fn corrected_trace(&self, raw: i32, site: &str, alpha: i32, beta: i32) -> i32 {
        let value = self.corrected(raw);
        let board = self.pos.board();
        let learned = self.corrhist.correction(board);
        #[cfg(feature = "corrhist-mateguard-medium")]
        let allowed = super::corrhist::correction_allowed(board, raw);
        #[cfg(not(feature = "corrhist-mateguard-medium"))]
        let allowed = true;
        TRACE_COUNT.with(|count| {
            let n = count.get();
            count.set(n + 1);
            if n < 250_000 {
                eprintln!("TRACE_STATIC\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    self.se_root_depth, site, board, raw, learned, allowed, value, alpha, beta);
            }
        });
        value
    }

'''
        needle="    fn has_repetition_history(&self) -> bool {"
        assert text.count(needle)==1
        text=text.replace(needle,hook+needle)
        text+='\nthread_local! { static TRACE_COUNT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }\n'
        path.write_text(text)
        path=copy/"src/bin/coach2-search-lab.rs"
        text=path.read_text().replace('let r = search.best_move(depth, &Options::default());',
            'if std::env::var("DIAG_KS").as_deref() == Ok("false") { search.set_king_safety(false); }\n        let r = search.best_move(depth, &Options::default());')
        path.write_text(text)
        feat=("coach3-corrhist" if kind=="pawn" else "corrhist-mateguard-medium")+",coach3-king-safety"
        tracer=build(copy,"trace-"+kind,feat)
        for ks in [False,True]:
            f=fields();data="\t".join([f[0],f[1],f[2],"6"])+"\n"
            # Run a public-UCI KS-off ordinary build only to verify trace output if needed.
            if ks:
                plain=run([str(engines["current-"+kind]["lab"])],input=data,text=True,capture_output=True,timeout=300).stdout
            else:
                plain=run([str(engines["original-"+kind]["lab"])],input=data,text=True,capture_output=True,timeout=300).stdout
            done=run([str(tracer["lab"])],input=data,text=True,capture_output=True,timeout=300,env={**os.environ,"DIAG_KS":str(ks).lower()})
            assert done.stdout==plain,("instrumentation changed search",kind,ks)
            key=kind+"-"+str(ks).lower()
            (OUT/("trace-"+key+".tsv")).write_text(done.stderr)
            parsed=[]
            for line in done.stderr.splitlines():
                if not line.startswith("TRACE_STATIC\t"):continue
                _,d,site,fen,raw,corr,allowed,value,alpha,beta=line.split("\t")
                parsed.append({"rootDepth":int(d),"site":site,"fen":fen,"raw":int(raw),"correction":int(corr),
                               "allowed":allowed=="true","value":int(value),"alpha":int(alpha),"beta":int(beta)})
            assert len(parsed)<250000,"trace cap reached"
            traces[key]=parsed
    conclusions={}
    for ks in [False,True]:
        a=traces["pawn-"+str(ks).lower()];b=traces["g2-"+str(ks).lower()]
        first_effect=None;first_path=None
        for i,(p,g) in enumerate(zip(a,b)):
            identity=lambda r:(r["rootDepth"],r["site"],r["fen"],r["raw"],r["alpha"],r["beta"])
            if identity(p)!=identity(g):
                first_path={"event":i,"pawn":p,"g2":g};break
            if p["value"]!=g["value"] and first_effect is None:
                first_effect={"event":i,"pawn":p,"g2":g,"standPatCutoffDiffers":p["site"]=="qsearch" and (p["value"]>=p["beta"])!=(g["value"]>=g["beta"]),
                              "alphaUpdateDiffers":(p["value"]>p["alpha"])!=(g["value"]>g["alpha"])}
        conclusions[str(ks).lower()]={"firstNumericalEffect":first_effect,"firstPathOrWindowDivergence":first_path,
                                     "eventsPawn":len(a),"eventsG2":len(b),"traceDidNotChangeOutput":True}
    dump(OUT/"trace-summary.json",conclusions);print("CORRECTION_CAUSE "+json.dumps(conclusions),flush=True)
    compact={k:v for k,v in result.items() if k not in ["original","matrix"]}
    compact["original"]=[{k:v for k,v in r.items() if k!="stdout"} for r in result["original"]]
    compact["matrix"]=[{k:v for k,v in r.items() if k!="stdout"} for r in result["matrix"]]
    dump(OUT/"context-summary.json",compact)
def windows():
    import urllib.request,zipfile
    pack=next((ROOT/"download-pack").rglob("coach32-g2-10s-pack.zip"))
    assert hashlib.sha256(pack.read_bytes()).hexdigest()=="f46570427edc247e19d42d2e3e8808dcd352372ead251af97b9fd46d029d3c11"
    folder=ROOT/"actual-pack";folder.mkdir()
    with zipfile.ZipFile(pack) as z:z.extractall(folder)
    control=next(folder.rglob("coach31-rc-v3.exe"))
    assert hashlib.sha256(control.read_bytes()).hexdigest()=="146313de7adb99037c2e81c3d2b5404f87e450512c1f3f5c6615f59ba2d2f724"
    released=OUT/"Coach-3.1.0.exe"
    urllib.request.urlretrieve("https://github.com/sirslice71/Coach-Chess-Engine/releases/download/v3.1.0/Coach-3.1.0.exe",released)
    assert hashlib.sha256(released.read_bytes()).hexdigest()=="9eb1da2811f8ffdd76062dda9cc55898f1ffb4628049fe404623525b17090f5b"
    jobs=[r.split("\t") for r in (SRC/"reference-inputs/coach2-search-jobs.tsv").read_text().splitlines() if r.strip()]
    def payload(rows):
        cmd=["uci","setoption name Hash value 16","setoption name OpeningVariety value false","setoption name TimeManagerV2 value false","setoption name KingSafety value true"]
        for ident,fen,moves,d in rows:
            pos="position "+("startpos" if fen=="startpos" else "fen "+fen)
            if moves:pos+=" moves "+moves
            cmd+=["ucinewgame",pos,"go depth "+str(d),"isready"]
        return "\n".join(cmd+["quit"])+"\n"
    cases=[(r[0],r[1],r[2],10) for r in jobs]
    for item in json.loads((SRC/"reference-inputs/coach31-sts20.json").read_text())["positions"]:
        b,ops=chess.Board.from_epd(item["epd"]);cases.append((ops["id"],b.fen(),"",10))
    assert len(jobs)==37 and len(cases)==57
    proof=[]
    for label,rows in [("search37",jobs),("RC57",cases)]:
        data=payload(rows)
        texts=[]
        for name,engine in [("pack-control",control),("published31",released)]:
            done=run([str(engine)],input=data,text=True,capture_output=True,timeout=1800)
            (OUT/(label+"-"+name+".txt")).write_text(done.stdout)
            lines=done.stdout.splitlines()
            expected="id name Coach3 "+("3.0.0" if name=="pack-control" else "3.1.0")+" (Coach2 port)"
            assert expected in lines
            normalized="\n".join(l for l in lines if not l.startswith("id name "))+"\n"
            assert sum(l.startswith("bestmove ") for l in lines)==len(rows)
            texts.append(normalized)
        assert texts[0]==texts[1],label+": published binary/actual pack control differs beyond identity"
        proof.append({"pack":label,"rows":len(rows),"allOutputExceptVersionIdentityIdentical":True,
                      "outputSha256WithoutIdentity":hashlib.sha256(texts[0].encode()).hexdigest()})
    result={"packSource":"50aea558c74560b6fa96ae2e71fc62adb20cc5dc","releaseCommit":"8be187e301062810d0acd5d743971f54d37ff70b",
            "releaseExeSha256":hashlib.sha256(released.read_bytes()).hexdigest(),"actualControlSha256":hashlib.sha256(control.read_bytes()).hexdigest(),
            "proof":proof,"note":"Playing-engine equality, not literal ancestry or binary-hash identity. Only UCI id name version line excluded; search/option/score/node/PV lines untouched."}
    dump(OUT/"pack-vs-release.json",result);print("PACK_VS_RELEASE "+json.dumps(result),flush=True)
if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("mode",choices=["diagnostic","windows"]);a=p.parse_args()
    {"diagnostic":diagnostic,"windows":windows}[a.mode]()
