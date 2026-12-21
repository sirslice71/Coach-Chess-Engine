import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import chess
import chess.pgn
from check_run import validate, latest

class GateTests(unittest.TestCase):
    def test_positive_negative_and_cli(self):
        for fault in ("pass","no-complete","incomplete","counts","net","teacher","format","pgn"):
            with self.subTest(fault=fault), tempfile.TemporaryDirectory() as tmp:
                root=Path(tmp);run=root/"selfplay"/"run-test";run.mkdir(parents=True)
                teacher=root/"stockfish.exe";teacher.write_bytes(b"teacher")
                (run/"net.snapshot.bin").write_bytes(b"net")
                sha=lambda b:hashlib.sha256(b).hexdigest()
                meta=dict(schema=3,score_units="wdl-logit-400-cap-1000-v1",dataset_id="fixture",net_sha256=sha(b"net"),
                    stockfish_sha256=sha(b"teacher"),stockfish_name="Stockfish 19",
                    policy=dict(weight_disagreement=False,disagreement_wdl=10))
                fen=chess.STARTING_FEN
                (run/"positions-00.txt").write_text(f"{fen} | 0 | 1.0\n")
                (run/"scores-00.tsv").write_text("game_id\tfen\tstockfish_cp_white\tcoach_cp_white\tresult_white\tweight\traw_stockfish_cp_white\tsf_w\tsf_d\tsf_l\tdisagreement_points\n0\t"+fen+"\t0\t0\t1.0\t1\t0\t0\t1000\t0\t0\n")
                (run/"games-00.tsv").write_text("game_id\tresult_white\tmoves\n0\t1.0\te2e4\n")
                (run/"zobrist.bin").write_bytes(b"12345678")
                counts=dict(positions=1,weighted_rows=1,games=1,resolved_games=1,unresolved_games=0,
                    histogram_points_0_5_5_10_10_20_20_40_40_100=[1,0,0,0,0])
                game=chess.pgn.Game();game.headers.update(DatasetId="fixture",GameId="0",Result="1-0",
                    NetSHA256=meta["net_sha256"],Stockfish="Stockfish 19",StockfishSHA256=meta["stockfish_sha256"])
                game.add_variation(chess.Move.from_uci("e2e4"))
                pgn=root/"games.pgn";pgn.write_text(str(game)+"\n\n")
                stats=dict(counts,complete=True,pgn_path=str(pgn),stockfish_path=str(teacher),
                    net_sha256=meta["net_sha256"],stockfish_sha256=meta["stockfish_sha256"],stockfish_name="Stockfish 19")
                checkpoint=dict(counts=counts.copy(),lengths=[(run/p).stat().st_size for p in
                    ("positions-00.txt","scores-00.tsv","games-00.tsv","zobrist.bin")])
                for name,obj in (("metadata",meta),("stats",stats),("checkpoint",checkpoint)):
                    (run/(name+".json")).write_text(json.dumps(obj))
                (run/"COMPLETE").touch()
                if fault=="no-complete":(run/"COMPLETE").unlink()
                elif fault=="incomplete":(run/"INCOMPLETE").touch()
                elif fault=="counts":
                    stats["games"]+=1;(run/"stats.json").write_text(json.dumps(stats))
                elif fault=="net":(run/"net.snapshot.bin").write_bytes(b"wrong")
                elif fault=="teacher":teacher.write_bytes(b"wrong")
                elif fault=="format":
                    path=run/"positions-00.txt";path.write_text(path.read_text().replace(" | "," : ",1))
                elif fault=="pgn":pgn.write_text("")
                before={p.name:p.read_bytes() for p in run.iterdir()}
                if fault=="pass":
                    self.assertTrue(validate(run).startswith("PASS:"));self.assertEqual(latest(root),run)
                else:
                    with self.assertRaises((ValueError,OSError)):validate(run)
                result=subprocess.run([sys.executable,str(Path(__file__).with_name("check_run.py")),str(run)],capture_output=True,text=True)
                self.assertEqual(result.returncode,0 if fault=="pass" else 1,result.stderr)
                self.assertTrue(("PASS:" in result.stdout) if fault=="pass" else result.stderr.startswith("FAIL:"))
                self.assertEqual(before,{p.name:p.read_bytes() for p in run.iterdir()})

    def test_latest_skips_old_schema_zero_game_skeleton_and_training_copy(self):
        import os
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);base=root/"selfplay";base.mkdir()
            for index,(name,schema,games,training) in enumerate([
                ("good",3,2,False),("schema2",2,10,False),
                ("skeleton",3,0,False),("training",3,10,True),("unfinished",3,10,False)]):
                folder=base/name;folder.mkdir()
                (folder/"metadata.json").write_text(json.dumps(dict(schema=schema,
                    score_units="wdl-logit-400-cap-1000-v1",relabelled_training_only=training)))
                (folder/"checkpoint.json").write_text(json.dumps({"counts":{"games":games,"positions":5}}))
                (folder/"COMPLETE").touch()
                if name=="unfinished":(folder/"COMPLETE").unlink()
                os.utime(folder,(100+index,100+index))
            malformed=base/"newest-broken";malformed.mkdir()
            (malformed/"metadata.json").write_text("{")
            self.assertEqual(latest(root),base/"good")
            (base/"good"/"checkpoint.json").write_text('{"counts":{"games":0,"positions":0}}')
            with self.assertRaises(ValueError):latest(root)
if __name__=="__main__":unittest.main()

