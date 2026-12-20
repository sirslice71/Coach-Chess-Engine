"""Exactly two self-play games; independent legal replay and training-row audit."""
import csv,hashlib,io,json,os,subprocess,sys,time,urllib.request,zipfile
from pathlib import Path
import chess
ROOT=Path.cwd();OUT=ROOT/"datagen-artifacts";OUT.mkdir(exist_ok=True)
def run(args,**kw):return subprocess.run(args,check=True,**kw)
def main():
    book_data=urllib.request.urlopen("https://raw.githubusercontent.com/official-stockfish/books/37751b08db745aa02babfa74056dd1168b9da803/8moves_v3.pgn.zip",timeout=120).read()
    assert hashlib.sha1(("blob %d\0"%len(book_data)).encode()+book_data).hexdigest()=="572bcf2eff104c51c64e796313f0589ce97e7044"
    with zipfile.ZipFile(io.BytesIO(book_data)) as z:
        name=next(n for n in z.namelist() if n.endswith("8moves_v3.pgn"))
        book=OUT/"8moves_v3.pgn";book.write_bytes(z.read(name))
    assert hashlib.sha256(book.read_bytes()).hexdigest()=="5835239f88cc2c7511b177c32392a69f3ede21819cf0616f80a7f907cd21d17e"
    net=OUT/"ci test net.bin"
    run([sys.executable,"coach4/tools/make_test_net.py",str(net)])
    best=OUT/"BEST_NET.txt"
    best.write_text('"ci test net.bin"\nSHA-256: fixture\nCI selection\n',encoding="utf-8-sig")
    teacher=Path("/usr/games/stockfish")
    if sys.platform=="win32":
        source="https://github.com/official-stockfish/Stockfish/releases/download/sf_17.1/stockfish-windows-x86-64-avx2.zip"
        data=urllib.request.urlopen(source,timeout=180).read()
        external=OUT/"stockfish-external";external.mkdir()
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            for n in z.namelist():assert (external/n).resolve().is_relative_to(external.resolve())
            z.extractall(external)
        teacher=next(external.rglob("stockfish*.exe")).resolve()
    exe=ROOT/("coach3/target/release/coach4-datagen"+(".exe" if sys.platform=="win32" else ""))
    folder=OUT/"smoke"
    cmd=[str(exe),"--best-net",str(best),"--book",str(book),"--stockfish",str(teacher),
         "--out",str(folder),"--games","2","--threads","2","--nodes","5000","--sf-nodes","50000",
         "--seed","12345","--max-plies","160","--win-cp","2000","--win-plies","4",
         "--draw-cp","1999","--draw-plies","8","--adjudicate-after","32",
         "--weight-disagreement","--disagreement-cp","1"]
    (OUT/"command.json").write_text(json.dumps(cmd,indent=2))
    start=time.perf_counter()
    done=run(cmd,capture_output=True,text=True,timeout=1200)
    seconds=time.perf_counter()-start
    (OUT/"smoke.log").write_text(done.stdout+"\n"+done.stderr);print(done.stdout,flush=True)
    stats=json.loads((folder/"stats.json").read_text())
    assert stats["complete"] and stats["games"]==2 and stats["positions"]>0
    assert (folder/"COMPLETE").exists() and not (folder/"INCOMPLETE").exists()
    games={}
    for path in folder.glob("games-*.tsv"):
        for row in csv.DictReader(path.open(),delimiter="\t"):
            moves=row["moves"].split();board=chess.Board();boards=[board.copy()]
            assert 4<=int(row["random_plies"])<=8
            for text in moves:
                mv=chess.Move.from_uci(text);assert mv in board.legal_moves
                board.push(mv);boards.append(board.copy())
            games[row["game_id"]]=(row,moves,boards)
    assert len(games)==2
    unique=[];expected_lines=[]
    for path in folder.glob("scores-*.tsv"):
        for row in csv.DictReader(path.open(),delimiter="\t"):
            game,moves,boards=games[row["game_id"]];ply=int(row["ply"])
            p=chess.Board(row["fen"]);played=chess.Move.from_uci(row["move"])
            assert p.board_fen()==boards[ply].board_fen() and p.turn==boards[ply].turn
            assert p.halfmove_clock==boards[ply].halfmove_clock and p.fullmove_number==boards[ply].fullmove_number
            assert not p.is_check() and played in p.legal_moves
            assert not p.is_capture(played) and not played.promotion and not p.is_castling(played)
            prev=chess.Move.from_uci(moves[ply-1])
            assert not boards[ply-1].is_capture(prev) and not prev.promotion
            assert int(row["coach_nodes"])<=5000 and int(row["sf_nodes"])>0
            assert abs(int(row["coach_cp_white"]))<90000 and abs(int(row["stockfish_cp_white"]))<=10000
            assert row["result_white"]==game["result_white"] and row["result_white"] in ["0.0","0.5","1.0"]
            weight=int(row["weight"])
            delta=abs(int(row["coach_cp_white"])-int(row["stockfish_cp_white"]))
            assert weight==(2 if delta>=1 else 1)
            expected_lines += [row["fen"]+" | "+row["stockfish_cp_white"]+" | "+row["result_white"]]*weight
            unique.append(row)
    actual_lines=[l for p in folder.glob("positions-*.txt") for l in p.read_text().splitlines()]
    assert sorted(actual_lines)==sorted(expected_lines)
    assert len(unique)==stats["positions"] and len(actual_lines)==stats["weighted_rows"]
    assert sum(stats["histogram_0_49_50_99_100_199_200_399_400plus"])==len(unique)
    if sys.platform=="win32":
        escaped=str(teacher).replace("'","''")
        code="@((Get-CimInstance Win32_Process) | Where-Object { $_.ExecutablePath -eq '"+escaped+"' }).Count"
        remaining=int(subprocess.check_output(["pwsh","-NoProfile","-Command",code],text=True).strip())
    else:
        remaining=0
        for p in Path("/proc").glob("[0-9]*/exe"):
            try:remaining+=int(Path(os.readlink(p))==teacher.resolve())
            except (OSError,PermissionError):pass
    assert remaining==0,"Orphan Stockfish process"
    summary={"base":os.environ["BASE_COMMIT"],"games":2,"legalGamesReplayed":2,"positions":len(unique),
       "weightedRows":len(actual_lines),"secondsIncludingBookAndNetLoad":seconds,
       "positionsPerHourEndToEnd":3600*len(unique)/seconds,"generatorStats":stats,
       "coachNodes":5000,"teacherNodes":50000,"workers":2,"platform":sys.platform,"orphanStockfish":remaining,
       "bestNetSelection":"UTF-8 BOM, quoted relative path with spaces, metadata lines",
       "testNetSha256":hashlib.sha256(net.read_bytes()).hexdigest(),
       "bookSha256":hashlib.sha256(book.read_bytes()).hexdigest(),
       "limits":"Synthetic material net, short CI-only draw adjudication; hosted throughput is NOT a PC forecast or training-quality result.",
       "stockfishIdentity":[p.read_text() for p in folder.glob("teacher-*.txt")]}
    (OUT/"summary.json").write_text(json.dumps(summary,indent=2));print("DATAGEN_SMOKE "+json.dumps(summary),flush=True)
if __name__=="__main__":main()
