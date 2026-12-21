import unittest
from relabel_schema3 import mapped
class RelabelMath(unittest.TestCase):
    def test_from_raw_wdl_not_previously_capped_label(self):
        self.assertEqual(mapped(750,0,250,0.5),220)
        self.assertEqual(mapped(750,0,250,1),439)
        self.assertEqual(mapped(1000,0,0,0.5),1000)
        self.assertEqual(mapped(0,0,1000,0.5),-1000)
        self.assertEqual(mapped(0,1000,0,0.5),0)
        with self.assertRaises(ValueError):mapped(1,1,1,1)


class RawRelabelMath(unittest.TestCase):
    def test_raw_scale_ignores_binary_wdl_and_keeps_gradation(self):
        from label_transforms import raw_spec,value,specification,RAW_UNITS
        spec=raw_spec(scale=1.7,cap=2500)
        row={"raw_stockfish_cp_white":"123","sf_w":"1000","sf_d":"0","sf_l":"0"}
        self.assertEqual(value(row,spec),209)
        self.assertEqual(value({**row,"raw_stockfish_cp_white":"-123"},spec),-209)
        self.assertEqual(value({**row,"raw_stockfish_cp_white":"999"},raw_spec(scale=4,cap=2500)),2500)
        self.assertEqual(value({**row,"raw_stockfish_cp_white":"90000"},spec),2500)
        self.assertEqual(value({**row,"raw_stockfish_cp_white":"-32000"},spec),-2500)
        with self.assertRaises(ValueError):value({**row,"raw_stockfish_cp_white":"1000"},spec)
        with self.assertRaises(ValueError):specification({"score_units":RAW_UNITS,"label_transform":spec})
    def test_monotone_map_validation_interpolation_and_explicit_input(self):
        from label_transforms import validate_raw,value,raw_spec
        spec={"input":"raw_stockfish_cp_white","output":"leela_cp","mode":"monotone","cap":1000,
              "knots":[{"input_cp":-100,"leela_cp":-200},{"input_cp":0,"leela_cp":0},{"input_cp":100,"leela_cp":300}]}
        validate_raw(spec)
        self.assertEqual(value({"raw_stockfish_cp_white":"50"},spec),150)
        self.assertEqual(value({"raw_stockfish_cp_white":"-50"},spec),-100)
        with self.assertRaises(ValueError):validate_raw({**spec,"knots":list(reversed(spec["knots"]))})
        with self.assertRaises(ValueError):validate_raw({**spec,"input":"schema3_label_white"})
        with self.assertRaises(ValueError):raw_spec()
        with self.assertRaises(ValueError):raw_spec(scale=float("nan"))


class SymmetricTsv(unittest.TestCase):
    def test_symmetric_interpolate_extrapolate_clamp_and_mates(self):
        from pathlib import Path
        from label_transforms import raw_spec,value,map_value
        spec=raw_spec(map_file=Path(__file__).parent/"maps/leela-raw-cp-v1.tsv")
        self.assertEqual(spec["cap"],2500)
        knots=spec["knots"]
        self.assertEqual(len(knots),17)
        for raw in (0,1,25,100,305,500,700,999):
            self.assertEqual(value({"raw_stockfish_cp_white":str(raw)},spec),
                             -value({"raw_stockfish_cp_white":str(-raw)},spec))
        a,b=knots[-2:]
        raw=600
        expected=b["leela_cp"]+(raw-b["input_cp"])*(b["leela_cp"]-a["leela_cp"])/(b["input_cp"]-a["input_cp"])
        self.assertAlmostEqual(map_value(raw,knots),expected)
        self.assertGreater(map_value(raw,knots),b["leela_cp"])
        self.assertEqual(value({"raw_stockfish_cp_white":"900"},spec),2500)
        for raw,expected in ((32000,2500),(-32000,-2500),(99999,2500)):
            self.assertEqual(value({"raw_stockfish_cp_white":str(raw)},spec),expected)
        self.assertEqual(value({"raw_stockfish_cp_white":"","sf_mate_white":"-3"},spec),-2500)
        self.assertEqual(value({"raw_stockfish_cp_white":"","sf_mate_white":"0",
            "fen":"4k3/8/8/8/8/8/8/4K3 b - - 0 1"},spec),2500)
    def test_statistics_edges_phase_orientation_and_ratio_of_means(self):
        from relabel_statistics import Statistics,phase,EDGES
        self.assertEqual(EDGES,(-1000,-600,-400,-250,-150,-100,-50,-25,0,25,50,100,150,250,400,600,1000))
        fen="rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        stats=Statistics(2500)
        stats.add(dict(fen=fen,raw_stockfish_cp_white="25",coach_cp_white="10"),20,1)
        stats.add(dict(fen=fen,raw_stockfish_cp_white="25",coach_cp_white="90"),60,1)
        stats.add(dict(fen=fen.replace(" w "," b "),raw_stockfish_cp_white="0",coach_cp_white="2"),0,1)
        result=stats.report()
        r=next(r for r in result["breakdowns"] if r["phase"]==">=24" and r["side_to_move"]=="w" and r["raw_cp_bin"]=="(0,25]")
        self.assertEqual(r["mean_coach_over_mean_label"],1.25)
        self.assertEqual(r["mean_label_minus_mean_coach"],-10)
        zero=next(r for r in result["breakdowns"] if r["phase"]==">=24" and r["side_to_move"]=="b" and r["rows"])
        self.assertIsNone(zero["mean_coach_over_mean_label"])
        self.assertEqual(zero["mean_label_minus_mean_coach"],-2)
        self.assertEqual(result["share_weight_2"],0)
        self.assertEqual(phase("4k3/8/8/8/8/8/R6R/3NK3 w - - 0 1"),"12-23")
        self.assertEqual(phase("4k3/8/8/8/8/8/8/3BK3 w - - 0 1"),"<12")

class SecondPassCheck(unittest.TestCase):
    def test_one_thousand_distinct_random_rows_and_tamper_failure(self):
        import csv,random,tempfile
        from pathlib import Path
        from relabel_self_check import verify
        from label_transforms import raw_spec,value,chance
        with tempfile.TemporaryDirectory() as tmp:
            source=Path(tmp)/"source";out=Path(tmp)/"out";source.mkdir();out.mkdir()
            spec=raw_spec(scale=1.5,cap=2500)
            policy={"weight_disagreement":False,"disagreement_wdl":10}
            rows=[]
            for i in range(1100):
                raw=i%900
                rows.append(dict(fen="4k3/8/8/8/8/8/8/4K3 w - - 0 1",raw_stockfish_cp_white=str(raw),
                    coach_cp_white="10",stockfish_cp_white="0",result_white="0.5",weight="1",disagreement_points="0"))
            def write(folder,values):
                with (folder/"scores-00.tsv").open("w",newline="") as h:
                    writer=csv.DictWriter(h,fieldnames=list(values[0]),delimiter="\t");writer.writeheader();writer.writerows(values)
            write(source,rows)
            revised=[]
            for row in rows:
                label=value(row,spec);delta=100*abs(chance(10,spec)-chance(label,spec))
                revised.append({**row,"stockfish_cp_white":str(label),"disagreement_points":str(delta)})
            write(out,revised)
            result=verify(source,out,spec,policy,1100,seed=123)
            self.assertTrue(result["passed"]);self.assertEqual(result["checked"],1000)
            index=random.Random(123).sample(range(1100),1000)[0]
            revised[index]["stockfish_cp_white"]="999"
            write(out,revised)
            with self.assertRaisesRegex(ValueError,"self-check failed"):verify(source,out,spec,policy,1100,seed=123)
class RowFilter(unittest.TestCase):
    def test_400_boundary_mates_and_independent_filtered_check(self):
        import csv,tempfile
        from pathlib import Path
        from relabel_self_check import verify
        from label_transforms import raw_spec,value,chance
        with tempfile.TemporaryDirectory() as tmp:
            source=Path(tmp)/"source";out=Path(tmp)/"out";source.mkdir();out.mkdir()
            spec=raw_spec(scale=1,cap=2500);policy={"weight_disagreement":False,"disagreement_wdl":10}
            rows=[dict(fen="4k3/8/8/8/8/8/8/4K3 w - - 0 1",raw_stockfish_cp_white=str(x),sf_mate_white=m,
                       coach_cp_white="0",stockfish_cp_white="0",result_white="0.5",weight="1",disagreement_points="0")
                  for x,m in [(-401,""),(-400,""),(0,""),(400,""),(401,""),(0,"3")]]
            def write(folder,data):
                with (folder/"scores-00.tsv").open("w",newline="") as h:
                    w=csv.DictWriter(h,fieldnames=list(rows[0]),delimiter="\t");w.writeheader();w.writerows(data)
            write(source,rows)
            kept=[dict(r,stockfish_cp_white=str(value(r,spec)),disagreement_points=str(100*abs(chance(0,spec)-chance(value(r,spec),spec))))
                  for r in rows[1:4]]
            write(out,kept)
            result=verify(source,out,spec,policy,3,seed=1,max_abs_raw=400)
            self.assertTrue(result["passed"]);self.assertEqual(result["checked"],3)
            write(out,kept+[rows[0]])
            with self.assertRaises(ValueError):verify(source,out,spec,policy,3,seed=1,max_abs_raw=400)
if __name__=="__main__":unittest.main()



