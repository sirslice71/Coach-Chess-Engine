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
        with self.assertRaises(ValueError):value({**row,"raw_stockfish_cp_white":"90000"},spec)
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

if __name__=="__main__":unittest.main()
