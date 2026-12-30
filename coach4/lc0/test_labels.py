"""Hosted Windows fixtures, no PC assets. Run from repository root."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import pools
import run
from teacher import ENGINE, NET, ROOT, label, parse, team
from label_transforms import raw_spec

FEN="4k3/8/8/8/8/8/8/4K3 {} - - 0 {}"
FAKE=[sys.executable,"-B",str(Path(__file__).with_name("fake.py").resolve())]


class Labels(unittest.TestCase):
    def setUp(self):
        tmp=tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.data=Path(tmp.name)/"data space"
        self.src=self.data/"selfplay-relabel/run-1-leela-v2-raw400"
        self.src.mkdir(parents=True)
        self.out=self.data/"selfplay-lc0"
        self.dest=self.out/self.src.name
        self.net=self.data/"net.pb.gz"
        self.net.write_bytes(b"fixture")
        self.engine=Path(FAKE[-1])
        self.meta=dict(schema=3,dataset_id="1",uniform_weight=True,relabelled_training_only=True,
            row_filter=dict(max_abs_raw=400,mates_excluded=True),score_units="raw-sf-calibrated-to-leela-cap-v1",
            label_transform=raw_spec(map_file=run.MAPS/"leela-raw-cp-v2.tsv"))
        pools.save(self.src/"metadata.json",self.meta)
        (self.src/"COMPLETE").touch()
        (self.src/"games-00.tsv").write_bytes(b"games")
        self.fixture(7)

    def fixture(self,n):
        self.n=n
        self.fens=[FEN.format("wb"[i%2],i+1) for i in range(n)]
        pools.save(self.src/"stats.json",dict(positions=n,weighted_rows=n))
        (self.src/"zobrist.bin").write_bytes(b"12345678"*n)
        with (self.src/pools.TEXT).open("w") as text,(self.src/pools.SCORES).open("w") as scores:
            print("fen\tresult_white\tweight\tstockfish_cp_white\traw_stockfish_cp_white",file=scores)
            for i,fen in enumerate(self.fens):
                result=["0.0","1.0","0.5"][i%3]
                print(f"{fen} | 15 | {result}",file=text)
                print(f"{fen}\t{result}\t1\t15\t40",file=scores)

    def rewrite(self,score):
        pools.relabel(self.src,self.n,self.out,self.engine,self.net,score)

    def test_protocol(self):
        with team(FAKE,self.net,2) as score:
            self.assertEqual(score(self.fens[:2],100),[.12345,-.12345])
            self.assertEqual(score(self.fens[:2],1),[-.23456,.23456])
        self.assertEqual([label(q) for q in (1,-1,0,.12345,-.12345)],[2500,-2500,0,82,-82])
        with self.assertRaises(ValueError):
            parse(["info wdl 1000 0 0","bestmove a1a2"],"w",100)
        with self.assertRaises(ValueError):
            parse(["info string node (2) N: 100 (Q: 0.11111)","bestmove a1a2"],"w",100)

    @patch.object(pools,"BLOCK",3)
    def test_restart(self):
        original={p:pools.sha(p) for p in self.src.iterdir()}
        seen=[]
        with team(FAKE,self.net,2) as score:
            def fail(batch,nodes):
                if seen:
                    raise RuntimeError("cut")
                seen.extend(batch)
                return score(batch,nodes)
            with self.assertRaisesRegex(RuntimeError,"cut"):
                self.rewrite(fail)
            self.assertFalse(self.dest.exists())
            self.net.write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError,"changed"):
                self.rewrite(score)
            self.net.write_bytes(b"fixture")
            def resume(batch,nodes):
                seen.extend(batch)
                return score(batch,nodes)
            self.rewrite(resume)
        self.assertEqual(seen,self.fens)
        self.assertEqual(original,{p:pools.sha(p) for p in self.src.iterdir()})
        self.assertEqual(pools.verify(self.dest,pools.sha(self.engine),pools.sha(self.net)),self.src)
        result=(self.dest/pools.TEXT).read_text().splitlines()
        self.assertEqual(result,[s.replace(" | 15 | ",f" | {82 if i%2==0 else -82} | ")
                                  for i,s in enumerate((self.src/pools.TEXT).read_text().splitlines())])
        before={p:p.stat().st_mtime_ns for p in self.dest.iterdir()}
        self.rewrite(None)
        self.assertEqual(before,{p:p.stat().st_mtime_ns for p in self.dest.iterdir()})
        (self.dest/pools.TEXT).write_text("do not overwrite")
        with self.assertRaises(ValueError):
            self.rewrite(None)
        self.assertEqual((self.dest/pools.TEXT).read_text(),"do not overwrite")

    def test_validation(self):
        self.assertEqual(pools.sources(self.data),[(self.src,self.n)])
        copy=self.src.with_name("copy")
        shutil.copytree(self.src,copy)
        with self.assertRaisesRegex(ValueError,"Duplicate"):
            pools.sources(self.data)
        (copy/"INCOMPLETE").touch()
        self.meta["label_transform"]=raw_spec(map_file=run.MAPS/"leela-raw-cp-v1.tsv")
        pools.save(self.src/"metadata.json",self.meta)
        with self.assertRaisesRegex(ValueError,"V1"):
            pools.sources(self.data)
        with self.assertRaises(ValueError):
            run.holdout(self.data)

    def test_recipe(self):
        base=pools.read(ROOT/"loop/loop-config.json")
        extra=pools.read(ROOT/"loop/loop-config-lc0.json")
        self.assertEqual(extra["recipes"][:-2],base["recipes"])
        for i,recipe in enumerate(extra["recipes"][-2:]):
            old=base["recipes"][i]
            self.assertEqual(recipe,dict(old,name=old["name"]+"-lc0",labels="lc0"))
        self.rewrite(lambda batch,n:[.12]*len(batch))
        file=self.dest/"metadata.json"
        meta=pools.read(file)
        meta["lc0"].update(lc0Sha256=ENGINE,netSha256=NET)
        pools.save(file,meta)
        for shell in ("powershell.exe","pwsh.exe"):
            args=[shell,"-NoProfile","-ExecutionPolicy","Bypass","-File",str(ROOT/"loop/pools.ps1"),
                  "-Pack",str(ROOT/"pack"),"-Root",str(self.out),"-Given",str(self.dest/pools.TEXT)]
            self.assertIn("POOL_B64",subprocess.check_output(args+["-Lc0"],text=True))
            self.assertNotEqual(0,subprocess.run(args,capture_output=True).returncode)

    def test_loop_commands(self):
        from types import SimpleNamespace
        from unittest.mock import Mock
        config=ROOT/"loop/loop-config-lc0.json"
        for i,recipe in enumerate(pools.read(config)["recipes"][-2:]):
            loop=run.Loop(SimpleNamespace(config=config,approved=False,shell="powershell.exe"))
            loop.s=dict(recipe=recipe,cycle=i+5,actualShare=None,best="best.bin")
            loop.paths()
            loop.command=Mock()
            loop.execute("label")
            loop.execute("train")
            calls=[c.args for c in loop.command.call_args_list]
            self.assertEqual([c[1] for c in calls],["relabel_finetune_all","run_lc0_labels","night_finetune"])
            self.assertIn("-Lc0",calls[-1])
            self.assertEqual("-ScoreOnly" in calls[-1],bool(i))
            self.assertEqual(loop.training_pool.parent.name,"selfplay-lc0")

    def test_small_check(self):
        self.fixture(10000)
        sample=[dict(fen=fen,chunk_index=str(i%13),leela_white_cp=56 if i<41 else 55,raw_sf_white_cp=0)
                for i,fen in enumerate(self.fens[:412])]
        with patch.object(run,"holdout",return_value=(sample,"fake")), \
             patch.object(run,"team",side_effect=lambda cmd,w,n:team(FAKE,w,n)):
            run.check(self.data,self.engine,self.net,pools.sources(self.data))
            self.assertTrue(run.accuracy(sample,[.084]*412)["clear"])
            self.assertEqual(round(run.accuracy(sample,[.084]*412)["referencePP"],2),4.17)
        report=pools.read(self.data/"lc0-check.json")
        self.assertFalse(report["100"]["clear"])
        self.assertEqual([x["positions"] for x in report["timings"]],[10000,10000])
        self.assertFalse(self.out.exists())


if __name__=="__main__":
    unittest.main(verbosity=2)
