"""Exactly two self-play games; independent legal replay and training-row audit."""
import math,csv,hashlib,io,json,os,subprocess,sys,time,urllib.request,zipfile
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
    release="https://github.com/official-stockfish/Stockfish/releases/download/sf_19/"
    external=OUT/"stockfish-external";external.mkdir()
    if sys.platform=="win32":
        url=release+"stockfish-windows-x86-64-universal.zip"
        digest="3c8bf1f9ea66a09350a40df4f632288285ac206d99f33ab5842c408fc30b48a7"
    else:
        url=release+"stockfish-linux-x86-64-universal.tar.gz"
        digest="9defc0d4e55d49c65a6d042f3e571a39fcea499ade6dbe741b53b8c65e03611f"
    data=urllib.request.urlopen(url,timeout=180).read();assert hashlib.sha256(data).hexdigest()==digest
    if sys.platform=="win32":
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            for n in z.namelist():assert (external/n).resolve().is_relative_to(external.resolve())
            z.extractall(external)
        teacher=next(external.rglob("stockfish*.exe")).resolve()
    else:
        import tarfile
        with tarfile.open(fileobj=io.BytesIO(data),mode="r:gz") as tar:tar.extractall(external,filter="data")
        teacher=next(p for p in external.rglob("stockfish*") if p.is_file() and p.suffix not in [".md",".txt",".nnue"] and os.access(p,os.X_OK)).resolve()
    exe=ROOT/("coach3/target/release/coach4-datagen"+(".exe" if sys.platform=="win32" else ""))
    folder=OUT/"smoke"
    pgn=OUT/"coach-selfplay.pgn"
    cmd=[str(exe),"--pgn",str(pgn),"--best-net",str(best),"--book",str(book),"--stockfish",str(teacher),
         "--out",str(folder),"--games","2","--threads","2","--nodes","5000","--sf-nodes","50000",
         "--seed","12345","--max-plies","160","--win-cp","2000","--win-plies","4",
         "--draw-cp","1999","--draw-plies","8","--adjudicate-after","32",
         "--weight-disagreement","--disagreement-wdl","1"]
    (OUT/"command.json").write_text(json.dumps(cmd,indent=2))
    start=time.perf_counter()
    done=run(cmd,capture_output=True,text=True,timeout=1200)
    seconds=time.perf_counter()-start
    (OUT/"smoke.log").write_text(done.stdout+"\n"+done.stderr);print(done.stdout,flush=True)
    block=done.stdout[done.stdout.index("=== COACH4 DATAGEN FINAL SUMMARY ==="):]
    assert (folder/"RUN-SUMMARY.txt").read_text()==block
    stats=json.loads((folder/"stats.json").read_text())
    assert stats["complete"] and stats["games"]==2 and stats["positions"]>0
    assert (folder/"COMPLETE").exists() and not (folder/"INCOMPLETE").exists()
    metadata=json.loads((folder/"metadata.json").read_text())
    assert metadata["stockfish_name"].startswith("Stockfish 19")
    assert metadata["schema"]==3 and metadata["score_units"]=="wdl-logit-400-cap-1000-v1"
    assert metadata["stockfish_sha256"]==hashlib.sha256(teacher.read_bytes()).hexdigest()
    assert metadata["net_sha256"]==hashlib.sha256(net.read_bytes()).hexdigest()
    ready=done.stdout.index("DATAGEN_READY")
    for message in ("Net SHA-256: "+metadata["net_sha256"], "Stockfish id name: "+metadata["stockfish_name"], "Stockfish executable SHA-256: "+metadata["stockfish_sha256"]):
        assert message in done.stdout and done.stdout.index(message)<ready
    games={}
    for path in folder.glob("games-*.tsv"):
        for row in csv.DictReader(path.open(),delimiter="\t"):
            moves=row["moves"].split();board=chess.Board();boards=[board.copy()]
            assert 0<=int(row["random_plies"])<=2
            assert abs(int(row["start_stockfish_cp_white"]))<=150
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
            assert abs(int(row["coach_cp_white"]))<90000 and abs(int(row["stockfish_cp_white"]))<=1000
            assert row["result_white"]==game["result_white"] and row["result_white"] in ["0.0","0.5","1.0"]
            weight=int(row["weight"])
            chance=lambda cp:1/(1+math.exp(-max(-1000,min(1000,cp))/400))
            delta=100*abs(chance(int(row["coach_cp_white"]))-chance(int(row["stockfish_cp_white"])))
            assert weight==(2 if delta>1 else 1)
            assert abs(float(row["disagreement_points"])-delta)<1e-7
            assert sum(int(row[k]) for k in ("sf_w","sf_d","sf_l"))==1000
            assert abs(int(row["raw_stockfish_cp_white"]))<1000
            cutoff=game["sampling_stop_ply"]
            assert cutoff=="-" or ply<int(cutoff)
            expected_lines += [row["fen"]+" | "+row["stockfish_cp_white"]+" | "+row["result_white"]]*weight
            unique.append(row)
    actual_lines=[l for p in folder.glob("positions-*.txt") for l in p.read_text().splitlines()]
    assert sorted(actual_lines)==sorted(expected_lines)
    assert len(unique)==stats["positions"] and len(actual_lines)==stats["weighted_rows"]
    assert len({r["zobrist_key"] for r in unique})==len(unique)
    assert sum(stats["histogram_points_0_5_5_10_10_20_20_40_40_100"])==len(unique)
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
    # Resume an existing dataset and inherit saved label policy/seed.
    prepared=folder/"book.snapshot.uci"
    common=[str(exe),"--pgn",str(pgn),"--best-net",str(best),"--stockfish",str(teacher),"--threads","2"]
    resume=run(common+["--resume",str(folder),"--games","1"],capture_output=True,text=True,timeout=180)
    (OUT/"resume.log").write_text(resume.stdout+resume.stderr)
    after=json.loads((folder/"stats.json").read_text())
    assert after["games"]==3 and after["positions"]>=stats["positions"]
    from chess import pgn as chess_pgn
    def read_pgn():
        games=[]
        with pgn.open(encoding="utf-8") as handle:
            while (game:=chess_pgn.read_game(handle)) is not None:
                assert not game.errors;games.append(game)
        return games
    archived=read_pgn()
    assert len(archived)==3 and [int(g.headers["Round"]) for g in archived]==[1,2,3]
    for g in archived:
        assert g.headers["Event"]=="Coach selfplay" and g.headers["White"]==g.headers["Black"]=="Coach 4.0"
        assert g.headers["NetSHA256"]==metadata["net_sha256"] and g.headers["Stockfish"]=="Stockfish 19"
        assert g.headers["StockfishSHA256"]==metadata["stockfish_sha256"]
        assert g.headers["Nodes"]=="5000" and g.headers["SFNodes"]=="50000"
        for node in g.mainline():
            assert "sf=" in node.comment and "coach=" in node.comment
    before_pgn=pgn.read_bytes()

    rows=list(csv.DictReader((folder/"scores-00.tsv").open(),delimiter="\t"))
    assert len({r["zobrist_key"] for r in rows})==len(rows)==after["positions"]
    run(common+["--resume",str(folder),"--max-positions","1"],capture_output=True,text=True,timeout=180)
    capped=json.loads((folder/"stats.json").read_text())
    assert capped["games"]==after["games"] and capped["positions"]==after["positions"] and capped["stop_reason"]=="max-positions"
    baseline=(folder/"positions-00.txt").read_bytes()
    bad=OUT/"changed-net.bin";payload=bytearray(net.read_bytes());payload[0]^=1;bad.write_bytes(payload)
    failed=subprocess.run([str(exe),"--net",str(bad),"--stockfish",str(teacher),"--resume",str(folder),"--games","1"],capture_output=True,text=True,timeout=180)
    assert failed.returncode!=0 and "SHA-256" in failed.stderr
    assert (folder/"positions-00.txt").read_bytes()==baseline and (folder/"COMPLETE").exists()
    assert pgn.read_bytes()==before_pgn
    wrong=ROOT/("coach3/target/release/coach2-uci"+(".exe" if sys.platform=="win32" else ""))
    failed=subprocess.run([str(exe),"--net",str(net),"--stockfish",str(wrong),"--book",str(prepared),"--out",str(OUT/"wrong-teacher"),"--games","1"],capture_output=True,text=True,timeout=60)
    assert failed.returncode!=0 and "Stockfish 19" in failed.stderr
    legacy=OUT/"legacy";legacy.mkdir()
    (legacy/"positions-00.txt").write_text("legacy data")
    failed=subprocess.run([str(exe),"--net",str(net),"--stockfish",str(teacher),"--resume",str(legacy)],capture_output=True,text=True,timeout=60)
    assert failed.returncode!=0 and "Legacy/uncheckpointed" in failed.stderr
    assert (legacy/"positions-00.txt").read_text()=="legacy data"
    policy=["--book",str(prepared),"--seed","12345","--max-plies","160",
            "--win-cp","2000","--win-plies","4","--draw-cp","1999","--draw-plies","8","--adjudicate-after","32"]
    modes={}
    for mode,flags,expected in [
        ("position-limit",["--max-positions","1"],"max-positions"),
        ("time-limit",["--minutes","0.001"],"minutes"),
        ("bench",["--bench","0.02"],"minutes")]:
        target=OUT/mode
        done=run(common+policy+["--out",str(target)]+flags,capture_output=True,text=True,timeout=180)
        (OUT/(mode+".log")).write_text(done.stdout+done.stderr)
        s=json.loads((target/"stats.json").read_text())
        assert s["complete"] and s["stop_reason"]==expected
        assert (target/"COMPLETE").exists() and not (target/"INCOMPLETE").exists()
        assert "=== COACH4 DATAGEN FINAL SUMMARY ===" in done.stdout
        if mode=="bench":
            assert s["bench"] and abs(s["session"]["active_seconds"]-1.2)<.01
            assert s["session"]["cpu_samples"]>0
            assert 0<=s["session"]["cpu_percent_machine"]<=100
            assert s["session"]["avg_coach_ms_per_searched_position"]>0
            assert s["session"]["avg_stockfish_ms_per_labelled_position"]>0
        modes[mode]=s
    target=OUT/"interrupt"
    command=common+policy+["--out",str(target),"--games","100000"]
    args_file=OUT/"interrupt-command.json";args_file.write_text(json.dumps(command))
    helper=[sys.executable,"coach4/datagen/ci_interrupt.py",str(args_file),str(OUT/"interrupt.log")]
    kwargs={}
    if sys.platform=="win32":
        info=subprocess.STARTUPINFO();info.dwFlags|=subprocess.STARTF_USESHOWWINDOW;info.wShowWindow=0
        kwargs={"creationflags":subprocess.CREATE_NEW_CONSOLE,"startupinfo":info}
    run(helper,timeout=240,**kwargs)
    interrupted=json.loads((target/"stats.json").read_text())
    assert interrupted["complete"] and interrupted["stop_reason"]=="ctrl-c" and interrupted["games"]>=1
    assert (target/"COMPLETE").exists() and not (target/"INCOMPLETE").exists()
    modes["interrupt"]=interrupted
    if sys.platform!="win32":
        for signame in ("SIGTERM","SIGHUP"):
            target=OUT/signame.lower()
            args_file=OUT/(signame+"-command.json")
            args_file.write_text(json.dumps(common+policy+["--out",str(target),"--games","100000"]))
            run([sys.executable,"coach4/datagen/ci_interrupt.py",str(args_file),str(OUT/(signame+".log")),signame],timeout=240)
            stopped=json.loads((target/"stats.json").read_text())
            assert stopped["complete"] and stopped["stop_reason"]=="ctrl-c"
            assert not (OUT/"ACTIVE_RUN.txt").exists()
            modes[signame.lower()]=stopped
    target=OUT/"stop-file"
    process=subprocess.Popen(common+policy+["--out",str(target),"--games","100000"],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
    lines=[]
    while True:
        line=process.stdout.readline()
        assert line, "Generator exited before DATAGEN_READY"
        lines.append(line)
        if "DATAGEN_READY:" in line:
            break
    active_path=OUT/"ACTIVE_RUN.txt"
    assert Path(active_path.read_text().strip())==target.resolve()
    # Shared-PGN refusal must not create any dataset, snapshots or marker.
    refused=OUT/"pgn-refusal-parent"/"run"
    failed=subprocess.run(common+policy+["--out",str(refused),"--games","1"],capture_output=True,text=True,timeout=180)
    assert failed.returncode!=0 and not refused.exists()
    # Losing ACTIVE_RUN must not create a new run or mutate a completed resume.
    refused=OUT/"active-new-refused"
    failed=subprocess.run(common[:1]+common[3:]+policy+["--out",str(refused),"--games","1","--pgn",str(OUT/"other.pgn")],capture_output=True,text=True,timeout=180)
    assert failed.returncode!=0 and "ACTIVE_RUN" in failed.stderr
    assert not refused.exists() and not (OUT/"other.pgn").exists()
    before={p.name:p.read_bytes() for p in folder.iterdir() if p.is_file()}
    failed=subprocess.run(common[:1]+common[3:]+["--resume",str(folder),"--games","1","--pgn",str(OUT/"other.pgn")],capture_output=True,text=True,timeout=180)
    assert failed.returncode!=0 and "ACTIVE_RUN" in failed.stderr
    assert before=={p.name:p.read_bytes() for p in folder.iterdir() if p.is_file()}
    assert (folder/"COMPLETE").is_file() and not (folder/"INCOMPLETE").exists()
    assert not (OUT/"other.pgn").exists()
    assert Path(active_path.read_text().strip())==target.resolve()
    (target/"STOP").touch()
    rest,_=process.communicate(timeout=240)
    assert process.returncode==0, "".join(lines)+rest
    stopped=json.loads((target/"stats.json").read_text())
    assert stopped["complete"] and stopped["stop_reason"]=="stop-file" and stopped["games"]>=1
    assert not (target/"STOP").exists() and not active_path.exists()
    assert "Stop reason: stop-file" in (target/"RUN-SUMMARY.txt").read_text()
    modes["stop-file"]=stopped
    target=OUT/"label-scale"
    run(common+policy+["--out",str(target),"--games","1","--label-scale","0.5"],capture_output=True,text=True,timeout=180)
    scaled_stats=json.loads((target/"stats.json").read_text())
    assert json.loads((target/"metadata.json").read_text())["policy"]["label_scale"]==0.5
    modes["label-scale"]=scaled_stats
    archived=read_pgn()
    assert len(archived)==after["games"]+sum(v["games"] for v in modes.values())
    assert [int(g.headers["Round"]) for g in archived]==list(range(1,len(archived)+1))
    for g in archived:
        assert not g.errors
        assert all("sf=" in n.comment and "coach=" in n.comment for n in g.mainline())
    invalid_net=OUT/"invalid-network.bin";invalid_net.write_bytes(b"invalid")
    failed=subprocess.run([""+str(exe),"--net",str(invalid_net),"--stockfish",str(teacher),"--book",str(prepared),"--out",str(OUT/"bad-net-refused")],capture_output=True,text=True,timeout=180)
    assert failed.returncode!=0 and str(invalid_net) in failed.stderr
    assert not (OUT/"bad-net-refused").exists()
    old=OUT/"schema-two-refused";old.mkdir()
    (old/"metadata.json").write_text('{"schema":2}')
    (old/"checkpoint.json").write_text("{}")
    before={p.name:p.read_bytes() for p in old.iterdir()}
    failed=subprocess.run([str(exe),"--net",str(net),"--stockfish",str(teacher),"--resume",str(old)],capture_output=True,text=True,timeout=180)
    assert failed.returncode!=0 and "schema 3" in failed.stderr
    assert before=={p.name:p.read_bytes() for p in old.iterdir()}
    checker=[sys.executable,"coach4/datagen/check_run.py"]
    for target in [folder]+[OUT/name for name in modes]:
        checked=run(checker+[str(target)],capture_output=True,text=True,timeout=180)
        assert checked.stdout.startswith("PASS:")
        assert "Status: COMPLETE" in (target/"RUN-SUMMARY.txt").read_text()
        assert "Share of rows at label cap:" in (target/"RUN-SUMMARY.txt").read_text()
    source_before={p.name:p.read_bytes() for p in folder.iterdir() if p.is_file()}
    revised=OUT/"relabelled-half"
    run([sys.executable,"coach4/datagen/relabel_schema3.py","--source",str(folder),"--out",str(revised),"--label-scale","0.5"],timeout=180)
    assert source_before=={p.name:p.read_bytes() for p in folder.iterdir() if p.is_file()}
    assert json.loads((revised/"metadata.json").read_text())["relabelled_training_only"]
    assert (revised/"games-00.tsv").read_bytes()==(folder/"games-00.tsv").read_bytes()
    revised_before={p.name:p.read_bytes() for p in revised.iterdir() if p.is_file()}
    failed=subprocess.run(common[:1]+common[3:]+["--resume",str(revised),"--games","1"],capture_output=True,text=True,timeout=180)
    assert failed.returncode!=0 and "training-only" in failed.stderr
    assert revised_before=={p.name:p.read_bytes() for p in revised.iterdir() if p.is_file()}
    failed=subprocess.run(common+["--resume",str(folder),"--label-scale","0.5","--games","1"],capture_output=True,text=True,timeout=180)
    assert failed.returncode!=0 and "--label-scale" in failed.stderr
    assert source_before=={p.name:p.read_bytes() for p in folder.iterdir() if p.is_file()}
    from unittest.mock import patch
    from relabel_schema3 import rewrite as offline_rewrite
    raw_map=OUT/"synthetic-raw-map.json"
    raw_map.write_text(json.dumps({"schema":1,"input":"raw_stockfish_cp_white","output":"leela_cp",
        "knots":[{"input_cp":-999,"leela_cp":-1900},{"input_cp":0,"leela_cp":0},{"input_cp":999,"leela_cp":2100}]}))
    for mode in ("scale","map"):
        target=OUT/("raw-relabel-"+mode)
        options={"raw_cp_scale":1.7} if mode=="scale" else {"raw_cp_map":raw_map}
        with patch("subprocess.Popen",side_effect=AssertionError("Offline relabel must not start any process")):
            result=offline_rewrite(folder,target,label_cap=2500,**options)
        assert result["stockfish_searches"]==0
        assert source_before=={p.name:p.read_bytes() for p in folder.iterdir() if p.is_file()}
        meta=json.loads((target/"metadata.json").read_text())
        assert meta["score_units"]=="raw-sf-calibrated-to-leela-cap-v1"
        assert meta["label_transform"]["cap"]==2500 and meta["relabelled_training_only"]
        assert (target/"COMPLETE").is_file()
        validated=run(checker+[str(target)],capture_output=True,text=True,timeout=180)
        assert validated.stdout.startswith("PASS:")
        with (folder/"scores-00.tsv").open() as a,(target/"scores-00.tsv").open() as b:
            original=list(csv.DictReader(a,delimiter="\t"));changed=list(csv.DictReader(b,delimiter="\t"))
        assert len(original)==len(changed)
        for a,b in zip(original,changed):
            assert all(a[k]==b[k] for k in ("raw_stockfish_cp_white","sf_w","sf_d","sf_l","fen","result_white"))
        before={p.name:p.read_bytes() for p in target.iterdir() if p.is_file()}
        failed=subprocess.run(common[:1]+common[3:]+["--resume",str(target),"--games","1"],capture_output=True,text=True,timeout=180)
        assert failed.returncode!=0 and "training-only" in failed.stderr
        assert before=={p.name:p.read_bytes() for p in target.iterdir() if p.is_file()}
    symmetric=OUT/"symmetric-uniform"
    with patch("subprocess.Popen",side_effect=AssertionError("Uniform relabel must be offline")):
        uniform=offline_rewrite(folder,symmetric,raw_cp_map=ROOT/"coach4/datagen/maps/leela-raw-cp-v1.tsv",uniform_weight=True)
    assert uniform["stockfish_searches"]==0 and uniform["source_byte_unchanged"]
    assert uniform["self_check"]["passed"] and uniform["self_check"]["checked"]==min(1000,uniform["positions"])
    assert uniform["positions"]==uniform["weighted_rows"] and uniform["share_weight_2"]==0
    assert source_before=={p.name:p.read_bytes() for p in folder.iterdir() if p.is_file()}
    diagnostics=json.loads((symmetric/"RELABEL-STATS.json").read_text())
    assert diagnostics["rows"]==uniform["positions"]
    assert (symmetric/"RELABEL-STATS.txt").is_file()
    assert "Share at label cap:" in (symmetric/"RUN-SUMMARY.txt").read_text()
    with (symmetric/"scores-00.tsv").open() as handle:
        assert all(r["weight"]=="1" for r in csv.DictReader(handle,delimiter="\t"))
    filtered=OUT/"uniform-raw400"
    before={p.name:p.read_bytes() for p in folder.iterdir() if p.is_file()}
    with patch("subprocess.Popen",side_effect=AssertionError("Filtered relabel is offline")):
        selected=offline_rewrite(folder,filtered,raw_cp_map=ROOT/"coach4/datagen/maps/leela-raw-cp-v1.tsv",uniform_weight=True,max_abs_raw=400)
    assert before=={p.name:p.read_bytes() for p in folder.iterdir() if p.is_file()}
    from label_transforms import mate_sign
    with (folder/"scores-00.tsv").open() as h:original=list(csv.DictReader(h,delimiter="\t"))
    with (filtered/"scores-00.tsv").open() as h:kept=list(csv.DictReader(h,delimiter="\t"))
    indices=[i for i,r in enumerate(original) if mate_sign(r) is None and abs(int(r["raw_stockfish_cp_white"]))<=400]
    assert [r["fen"] for r in kept]==[original[i]["fen"] for i in indices]
    keys=(folder/"zobrist.bin").read_bytes()
    assert (filtered/"zobrist.bin").read_bytes()==b"".join(keys[i*8:i*8+8] for i in indices)
    assert selected["rows_kept"]==len(indices) and selected["rows_dropped"]==len(original)-len(indices)
    assert selected["self_check"]["passed"]
    assert "Max absolute raw filter: 400" in (filtered/"RUN-SUMMARY.txt").read_text()
    from check_run import validate as validate_filtered
    assert validate_filtered(filtered).startswith("PASS:")
    run([sys.executable,"coach4/datagen/test_relabel_scale.py"],timeout=60)
    bad_pgn=OUT/"pgn-is-directory";bad_pgn.mkdir()
    target=OUT/"summary-on-error"
    failed=subprocess.run(common[:1]+common[3:]+policy+["--out",str(target),"--games","1","--pgn",str(bad_pgn)],capture_output=True,text=True,timeout=180)
    assert failed.returncode!=0
    assert not target.exists(), "Invalid PGN preflight must not create a dataset"
    assert not (OUT/"ACTIVE_RUN.txt").exists()
    run([sys.executable,"coach4/datagen/test_check_run.py"],timeout=180)
    # Public 64-row fixture only; every quiet entry, never Sir's full source.
    import shutil,tempfile
    suffix=".exe" if sys.platform=="win32" else ""
    decoder=(ROOT/"coach4/datagen/scale-audit/target/release"/("coach-datagen-scale-audit"+suffix)).resolve()
    decoded=run([str(decoder),str(OUT/"january-prefix.bin")],capture_output=True,text=True)
    quiet_rows=[r for r in csv.DictReader(io.StringIO(decoded.stdout),delimiter="\t") if r["quiet"]=="true"]
    audit_out=OUT/"leela-scale-smoke"
    run([str(exe),"--leela-scale-audit",str(OUT/"january-prefix.bin"),"--positions",str(len(quiet_rows)),
         "--stockfish",str(teacher),"--audit-workers","1","--audit-out",str(audit_out),"--fixture"],timeout=240)
    audit=json.loads((audit_out/"audit.json").read_text())
    assert audit["positions"]==len(quiet_rows) and audit["teacher_nodes"]==50000
    assert (audit_out/"COMPLETE").is_file()
    # Independently call the production Teacher path; exact labels AND raw WDL
    # must agree with the complete audit on every quiet committed-fixture row.
    env=os.environ.copy();env.pop("COACH_DATAGEN_ARGS",None)
    reference=run([str(exe),"--audit-teacher",str(teacher),"50000"],
        input="".join(json.dumps(r["fen"])+"\n" for r in quiet_rows),
        capture_output=True,text=True,env=env,timeout=240)
    lines=reference.stdout.splitlines();assert json.loads(lines[0])["ready"]
    labels=[json.loads(line) for line in lines[1:]]
    with (audit_out/"leela-scale-audit.csv").open() as handle:actual=list(csv.DictReader(handle))
    assert len(labels)==len(actual)==len(quiet_rows)
    for expected,row in zip(labels,actual):
        for key,value in expected.items():
            if value is None:assert row[key]==""
            elif isinstance(value,float):assert abs(float(row[key])-value)<1e-10
            else:assert int(row[key])==value
    # Run the ACTUAL copied package from a foreign cwd; no repo-relative helper
    # or decoder/Cargo fallback can be required.
    detached_temp=tempfile.TemporaryDirectory(prefix="coach audit detached ")
    package=Path(detached_temp.name)/"tools";package.mkdir()
    shutil.copy2(exe,package/exe.name);shutil.copy2(decoder,package/decoder.name)
    for name in ("leela_scale_audit.py","scale_statistics.py"):
        shutil.copy2(ROOT/"coach4/datagen"/name,package/name)
    foreign=Path(detached_temp.name)/"foreign-cwd";foreign.mkdir()
    detached=OUT/"detached-audit-result"
    run([str(package/exe.name),"--leela-scale-audit",str(OUT/"january-prefix.bin"),
        "--positions","2","--stockfish",str(teacher),"--audit-workers","1",
        "--audit-out",str(detached),"--fixture"],cwd=foreign,env=env,timeout=240)
    detached_report=json.loads((detached/"audit.json").read_text())
    assert detached_report["datagen_sha256"]==hashlib.sha256(exe.read_bytes()).hexdigest()
    assert detached_report["decoder_sha256"]==hashlib.sha256(decoder.read_bytes()).hexdigest()
    run([sys.executable,"coach4/datagen/test_scale_audit.py"],timeout=60)
    (OUT/"audit-path-checks.json").write_text(json.dumps({
        "allQuietFixtureRows":len(quiet_rows),"rustTeacherParity":"pass",
        "boundTranscript64Rows":"Rust unit test","detachedActualPackage":"pass",
        "training":"HOLD"},indent=2))
    summary={"base":os.environ["BASE_COMMIT"],"games":2,"legalGamesReplayed":2,"positions":len(unique),
       "weightedRows":len(actual_lines),"secondsIncludingBookAndNetLoad":seconds,
       "positionsPerHourEndToEnd":3600*len(unique)/seconds,"generatorStats":stats,
       "coachNodes":5000,"teacherNodes":50000,"workers":2,"platform":sys.platform,"orphanStockfish":remaining,
       "bestNetSelection":"UTF-8 BOM, quoted relative path with spaces, metadata lines",
       "testNetSha256":hashlib.sha256(net.read_bytes()).hexdigest(),
       "bookSha256":hashlib.sha256(book.read_bytes()).hexdigest(),
       "limits":"Synthetic material net, short CI-only draw adjudication; hosted throughput is NOT a PC forecast or training-quality result.",
       "stockfishIdentity":[p.read_text() for p in folder.glob("teacher-*.txt")],
       "stockfishSha256":metadata["stockfish_sha256"],"netSha256":metadata["net_sha256"],
       "resumeGames":after["games"],"lifecycleModes":modes,"pgnGames":len(archived)}
    (OUT/"summary.json").write_text(json.dumps(summary,indent=2));print("DATAGEN_SMOKE "+json.dumps(summary),flush=True)
if __name__=="__main__":main()
