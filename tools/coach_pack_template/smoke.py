"""CI plumbing only: extreme artificial hypotheses, never candidate strength evidence."""
import hashlib, io, json, re, subprocess, time, urllib.request, zipfile
from pathlib import Path
ROOT=Path.cwd(); OUT=ROOT/"sprt-artifacts";OUT.mkdir(exist_ok=True)
def fetch(url):
    with urllib.request.urlopen(urllib.request.Request(url,headers={"User-Agent":"Coach-SPRT-smoke"}),timeout=180) as r:return r.read()
def sha(data):return hashlib.sha256(data).hexdigest()
def dump(p,v):p.write_text(json.dumps(v,indent=2)+"\n")
def unzip(data,folder):
    folder.mkdir(exist_ok=True)
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        for name in z.namelist():assert (folder/name).resolve().is_relative_to(folder.resolve())
        z.extractall(folder)
def main():
    import chess.pgn
    data=fetch("https://github.com/Disservin/fastchess/releases/download/v1.8.3-alpha/fastchess-windows-x86-64.zip")
    assert sha(data)=="e4c66cceec4122d0638022da55e6841487a1dd9a4819685893749dbd7c645033"
    unzip(data,OUT/"fastchess"); fast=next((OUT/"fastchess").rglob("fastchess.exe")).resolve()
    assert sha(fast.read_bytes())=="a7aa6762058e1f699809e9f3d1a35b609e90dbb2c3dde32d99099d641780eb9b"
    book=fetch("https://raw.githubusercontent.com/official-stockfish/books/37751b08db745aa02babfa74056dd1168b9da803/8moves_v3.pgn.zip")
    assert hashlib.sha1(("blob %d\0"%len(book)).encode()+book).hexdigest()=="572bcf2eff104c51c64e796313f0589ce97e7044"
    unzip(book,OUT/"book"); book=next((OUT/"book").rglob("8moves_v3.pgn")).resolve()
    assert sha(book.read_bytes())=="5835239f88cc2c7511b177c32392a69f3ede21819cf0616f80a7f907cd21d17e"
    exe=OUT/"Coach-3.1.0.exe"
    exe.write_bytes(fetch("https://github.com/sirslice71/Coach-Chess-Engine/releases/download/v3.1.0/Coach-3.1.0.exe"))
    assert sha(exe.read_bytes())=="9eb1da2811f8ffdd76062dda9cc55898f1ffb4628049fe404623525b17090f5b"
    results=[]; start=time.perf_counter()
    for name,elo0,elo1,rounds,want in [("forced-h1",-1000,-500,750,"PASS"),("forced-h0",500,1000,750,"REJECT"),("cap",0,.000001,2,"INCONCLUSIVE")]:
        folder=OUT/name;folder.mkdir()
        args=[str(fast),"-engine","cmd="+str(exe.resolve()),"name=Identity-A",
          "-engine","cmd="+str(exe.resolve()),"name=Identity-B",
          "-each","proto=uci","tc=10+0.1","option.Hash=16","option.OpeningVariety=false",
          "option.KingSafety=true","option.TimeManagerV2=false",
          "-openings","file="+str(book),"format=pgn","order=random","-srand","12345",
          "-rounds",str(rounds),"-games","2","-repeat","-concurrency","2","-ratinginterval","2",
          "-output","format=fastchess","-report","penta=true","-sprt","elo0="+str(elo0),"elo1="+str(elo1),
          "alpha=0.05","beta=0.05","model=logistic","-events","file=events.ndjson","info=false",
          "-pgnout","file=games.pgn"]
        dump(folder/"command.json",args)
        done=subprocess.run(args,cwd=folder,capture_output=True,text=True,timeout=900)
        output=done.stdout+"\n"+done.stderr;(folder/"match.log").write_text(output)
        print(output,flush=True);assert done.returncode==0
        assert not re.search("loses on time|lost on time|engine crashed|engine disconnected|illegal move|stalled connection",output,re.I)
        events=[json.loads(line) for line in (folder/"events.ndjson").read_text().splitlines() if line.strip()]
        final=[e for e in events if e["event"]=="tournament_finished"][-1]
        module=(ROOT/"tools/coach_pack_template/PackSprt.psm1").as_posix()
        command="Import-Module '"+module+"' -Force; Write-CoachPackSummary -LogPath match.log -EventsPath events.ndjson -OutputPath SUMMARY.txt -Cap "+str(rounds*2)+" | Out-Null"
        subprocess.run(["pwsh","-NoProfile","-Command",command],cwd=folder,check=True)
        summary=json.loads((folder/"SUMMARY.txt.json").read_text(encoding="utf-8-sig"))
        assert summary["Verdict"]==want,(name,summary,final)
        if name!="cap":
            assert summary["Games"]<1500
            assert final["reason"]==("sprt_h1" if want=="PASS" else "sprt_h0")
        else:assert summary["Games"]==4 and final["reason"] not in ["sprt_h1","sprt_h0"]
        games=[]
        with (folder/"games.pgn").open(encoding="utf-8-sig") as f:
            while (g:=chess.pgn.read_game(f)) is not None:
                assert not g.errors
                assert g.headers["Result"] in ["1-0","0-1","1/2-1/2"]
                assert not re.search("time forfeit|disconnect|crash|illegal|stalled"," ".join(g.headers.values()),re.I)
                board=g.board()
                for move in g.mainline_moves():
                    assert move in board.legal_moves;board.push(move)
                games.append(g)
        assert len(games)==summary["Games"]
        assert not summary["ReleaseScoreGate"]
        row={"case":name,"verdict":want,"games":len(games),"cap":rounds*2,"finishReason":final["reason"],
             "eloBounds":[elo0,elo1],"timeLosses":0,"crashes":0,"illegalMoves":0,"summary":summary}
        results.append(row);print("SPRT_SMOKE_CASE "+json.dumps(row),flush=True)
    final={"tests":results,"seconds":time.perf_counter()-start,"productionGamesStarted":0,
       "meaning":"Artificial SPRT plumbing tests with identical released engine, not candidate strength or acceptance."}
    dump(OUT/"smoke-summary.json",final);print("SPRT_SMOKE "+json.dumps(final),flush=True)
if __name__=="__main__":main()
