import unittest
from leela_scale_audit import fit,logit_cp,summarize
class Fits(unittest.TestCase):
    def test_known_multiplier_and_intercept(self):
        result=fit([(x,2*x+3) for x in [-300,-100,0,100,300]])
        self.assertAlmostEqual(result["slope"],2);self.assertAlmostEqual(result["intercept"],3)
        self.assertAlmostEqual(result["slope_through_zero"],2)
    def test_buckets_zero_denominators_and_cap_shares(self):
        rows=[dict(schema3_label_white=x,leela_white_cp=2*x,new_logit_white=float(x)) for x in [-400,-200,-100,0,100,200,400]]
        r=summarize(rows);self.assertEqual(r["suggested_label_scale"],2)
        self.assertFalse(r["approximately_one"])
        self.assertEqual(r["ratio_buckets"]["100-300"]["median_Leela_over_new"],2)
        self.assertEqual(r["share_Leela_abs_gt_1000"],0)
    def test_wdl_round_trip_and_malformed_rejected(self):
        self.assertEqual(logit_cp(0,1000,0),(0,0.0,0.5))
        self.assertEqual(logit_cp(1000,0,0),(1000,None,1.0))
        self.assertEqual(logit_cp(0,0,1000),(-1000,None,0.0))
        with self.assertRaises(ValueError):logit_cp(1,1,1)
if __name__=="__main__":unittest.main()
