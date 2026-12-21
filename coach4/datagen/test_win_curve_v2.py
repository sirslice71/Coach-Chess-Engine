import math,unittest
from fit_win_curve_v2 import fit_curve,sigmoid,logit,metrics
from label_transforms import raw_spec,map_value
from pathlib import Path
class WinCurve(unittest.TestCase):
    def test_fit_only_bins_mean_probability_not_mean_cp(self):
        # Exactly 17 unique x bins; the middle bin is not used in odd pairing.
        rows=[]
        for x in range(-8,9):
            rows.extend([(x*100,0),(x*100,1000 if x>0 else -1000 if x<0 else 0)])
        curve,bins=fit_curve(rows)
        self.assertEqual(len(curve),17)
        self.assertAlmostEqual(bins[-1]["leela_cp"],(sigmoid(0)+sigmoid(1000))/2)
        self.assertNotAlmostEqual(logit(bins[-1]["leela_cp"]),500)
        for a,b in zip(curve,reversed(curve)):
            self.assertAlmostEqual(a["input_cp"],-b["input_cp"])
            self.assertAlmostEqual(a["leela_cp"],-b["leela_cp"])
        self.assertTrue(all(a["leela_cp"]<=b["leela_cp"] for a,b in zip(curve,curve[1:])))
        self.assertTrue(math.isfinite(logit(0)) and math.isfinite(logit(1)))
    def test_committed_optional_map_and_metrics_do_not_fit_holdout(self):
        spec=raw_spec(map_file=Path(__file__).parent/"maps/leela-raw-cp-v2.tsv")
        for x in (0,20,150,400,700):
            self.assertAlmostEqual(map_value(x,spec["knots"]),-map_value(-x,spec["knots"]))
        before=[dict(k) for k in spec["knots"]]
        report=metrics([(20,9999),(-20,-9999)],spec["knots"])
        self.assertEqual(report["rows"],2);self.assertEqual(before,spec["knots"])
if __name__=="__main__":unittest.main()
