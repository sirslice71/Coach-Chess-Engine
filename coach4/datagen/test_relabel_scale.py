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
if __name__=="__main__":unittest.main()
