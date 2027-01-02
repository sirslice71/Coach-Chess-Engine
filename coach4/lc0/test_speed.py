"""Hosted Windows. Synthetic UCI, audit rows and V2 pools only."""
import contextlib
import sys
import unittest
from unittest.mock import patch

import pools
import run
import speed
import test_labels
from teacher import team


class Speed(unittest.TestCase):
    def setUp(self):
        self.fx = f = test_labels.Labels()
        f.setUp()
        self.addCleanup(f.doCleanups)
        f.fixture(2200)
        self.audit = [dict(fen=fen,chunk_index=str(i%13),leela_white_cp=55,raw_sf_white_cp=0)
                      for i,fen in enumerate(f.fens[:412])]

    def test_protocol(self):
        with patch.object(speed,"probe",return_value=(
                "id name Lc0 v0.32.1\noption name Backend type combo default cuda-auto "
                "var cuda-auto var cuda-fp16 var cuda var trivial\nuciok")):
            self.assertEqual(speed.backends(None),["cuda-auto","cuda-fp16","cuda"])
        with self.assertRaisesRegex(RuntimeError,"GPU memory"):
            with team(test_labels.FAKE,self.fx.net,1,"cuda",64):
                self.fail()
        with team(test_labels.FAKE,self.fx.net,1,"cuda-fp16",32) as score:
            for n in (25,50,100):
                self.assertEqual(score(self.fx.fens[:2],n),[.12345,-.12345])

    def test_matrix(self):
        f = self.fx
        timings = []
        @contextlib.contextmanager
        def fake(cmd, net, workers, backend, batch):
            self.assertEqual(workers,1)
            if batch == 64 and backend == "cuda":
                raise RuntimeError("Out of memory")
            def score(fens, nodes):
                if len(fens)==2000:
                    self.assertEqual(fens,f.fens[:2000])
                    timings.append((backend,batch,nodes))
                else:
                    self.assertEqual(fens,[x["fen"] for x in self.audit])
                return [.084]*len(fens)
            yield score

        inputs = pools.sources(f.data)
        with patch.object(speed,"backends",return_value=["cuda","cuda-fp16"]), \
                patch.object(speed,"holdout",return_value=(self.audit,"audit")), \
                patch.object(speed,"team",fake), \
                patch.object(speed.time,"perf_counter",side_effect=[v for i in range(1,12) for v in (0,i)]):
            speed.measure(f.data,f.engine,f.net,inputs)
            report = pools.read(f.data/"lc0-speed.json")
            self.assertTrue(report["complete"])
            self.assertFalse(f.out.exists())
            self.assertEqual(len(report["results"]),12)
            self.assertIn("error",report["results"][3])
            self.assertEqual(timings[7:],[("cuda",b,n) for b in (8,16) for n in (25,50)])
            row = report["results"][0]
            self.assertTrue(row["clear"])
            self.assertEqual(row["positionsPerSecond"],2000)
            with self.assertRaises(ValueError):
                speed.gate(f.data,report,dict(clear=True))
            with self.assertRaisesRegex(ValueError,"paired improvement"):
                speed.gate(f.data,report,dict(clear=True,qWhite=[0.0]*412))
            with patch.object(speed,"relabel") as publish:
                speed.full(f.data,f.engine,f.net,inputs,row["id"])
                self.assertEqual(publish.call_args.args[2],f.data/"selfplay-lc0-cuda-b8-n100")
                row["batch"]=64
                pools.save(f.data/"lc0-speed.json",report)
                with self.assertRaises(ValueError):
                    speed.full(f.data,f.engine,f.net,inputs,row["id"])

    def test_identity(self):
        f = self.fx
        f.rewrite(lambda batch,n:[.1]*len(batch))
        old = pools.sha(f.dest/"metadata.json")
        for setting in (speed.setting("cuda",8,100),speed.setting("cuda-fp16",16,100),
                        speed.setting("cuda-fp16",8,25)):
            root = f.data/("selfplay-lc0-"+setting["id"])
            def score(batch,n):
                self.assertEqual(n,setting["nodes"])
                return [.1]*len(batch)
            with self.assertRaises(ValueError):
                pools.relabel(f.src,f.n,f.out,f.engine,f.net,score,setting)
            pools.relabel(f.src,f.n,root,f.engine,f.net,score,setting)
            meta = pools.read(root/f.src.name/"metadata.json")["lc0"]
            self.assertEqual(meta["setting"],setting["id"])
            with self.assertRaises(ValueError):
                pools.verify(root/f.src.name,pools.sha(f.engine),pools.sha(f.net))
        self.assertEqual(old,pools.sha(f.dest/"metadata.json"))

    def test_lock(self):
        locks = []
        @contextlib.contextmanager
        def acquire(path):
            locks.append(path)
            yield
            locks.pop()
        def execute(args):
            self.assertEqual(locks,[run.SHARED,self.fx.data/"lc0-labels.lock"])
            self.assertFalse(args.prepare)
        with patch.object(sys,"argv",["run.py","speed","--data",str(self.fx.data)]), \
                patch.object(run,"lock",acquire),patch.object(run,"execute",side_effect=execute) as action, \
                patch.object(run.Loop,"busy",return_value=False),patch.object(run.time,"sleep"), \
                patch.object(run.time,"monotonic",side_effect=[0,181]):
            run.main()
            action.assert_called_once()


if __name__=="__main__":
    unittest.main(verbosity=2)
