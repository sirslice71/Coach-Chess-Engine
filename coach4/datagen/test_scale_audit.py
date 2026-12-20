import unittest, tempfile
from pathlib import Path
from unittest.mock import patch
import leela_scale_audit as audit
from scale_statistics import leela_chance,leela_cp,monotone_knots,mapped,comparisons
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

    def test_producer_formula_inverse_not_display_formula(self):
        for q in [-1,-0.9,-0.5,0,0.5,0.9,1]:
            self.assertAlmostEqual(leela_chance(leela_cp(q)),(q+1)/2)
        self.assertAlmostEqual(leela_chance(100)+leela_chance(-100),1)
    def test_both_binnings_and_signed_and_absolute_chance_gaps(self):
        rows=[dict(schema3_label_white=x,leela_white_cp=2*x,new_logit_white=float(x),chunk_index=i)
              for i,x in enumerate([-400,-200,-100,0,75,100,200,400])]
        result=summarize(rows)
        self.assertNotEqual(result["ratio_buckets"]["100-300"]["n"],
                            result["buckets_by_abs_new"]["100-300"]["n"])
        self.assertIsNotNone(result["chance_space"]["mean_new_minus_leela_pp"])
        self.assertGreater(result["chance_space"]["mean_absolute_pp"],0)
    def test_monotone_map_retains_ties_and_reports_independent_residuals(self):
        pairs=[(x,2*x+100*(x%3==0)) for x in range(-100,101)]
        knots=monotone_knots(pairs)
        self.assertEqual(len(knots),17)
        self.assertTrue(all(a["leela_cp"]<=b["leela_cp"] for a,b in zip(knots,knots[1:])))
        self.assertEqual(mapped(-200,knots),knots[0]["leela_cp"])
        result=comparisons(pairs,pairs[::5])
        self.assertEqual(result["monotone_residual"]["n"],len(pairs[::5]))
        tied=monotone_knots([(0,3),(0,7),(1,2),(2,9)])
        self.assertEqual(tied[0]["n"],2)
        self.assertEqual(tied[0]["leela_cp"],tied[1]["leela_cp"])
    def test_packaged_tools_are_resolved_without_cargo(self):
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory).resolve()
            for name in ("leela_scale_audit.py","coach4-datagen.exe","coach-datagen-scale-audit.exe"):
                (root/name).touch()
            with patch.object(audit,"__file__",str(root/"leela_scale_audit.py")),patch.object(audit.subprocess,"run") as run:
                self.assertEqual(audit.resolve_tool("coach4-datagen.exe"),root/"coach4-datagen.exe")
                self.assertEqual(audit.resolve_tool("coach-datagen-scale-audit.exe"),root/"coach-datagen-scale-audit.exe")
                with self.assertRaises(ValueError):audit.resolve_tool("missing.exe")
                run.assert_not_called()

    def test_raw_and_wdl_fits_use_identical_heldout_chunks(self):
        rows=[]
        for i,raw in enumerate(range(-200,201,10)):
            label=0 if abs(raw)<=100 else (1000 if raw>0 else -1000)
            rows.append(dict(raw_sf_white_cp=raw,leela_white_cp=2*raw,
                schema3_label_white=label,new_logit_white=float(label),chunk_index=i//5))
        report=summarize(rows)
        a=report["monotone_chunk_holdout"];b=report["raw_cp_fits"]["chunk_holdout"]
        self.assertEqual(a["single_slope_residual"]["n"],b["single_slope_residual"]["n"])
        self.assertAlmostEqual(report["raw_cp_fits"]["all_fit"]["slope_through_zero"],2)
        self.assertLess(b["single_slope_residual"]["rmse"],a["single_slope_residual"]["rmse"])
        self.assertEqual(b["single_slope_chance_residual"]["rmse_pp"],0)
if __name__=="__main__":unittest.main()


