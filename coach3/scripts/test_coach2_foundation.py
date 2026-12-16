import unittest
from verify_coach2_foundation import parse_tsv, compare, expected, FIELDS
class FoundationGateTests(unittest.TestCase):
    def test_header_count_duplicates_missing_extra_and_nonintegers_fail(self):
        for value in ["x\tx\n1\t2\n","x\ty\n1\n","x\ty\n1\t2\t3\n","x\ty\n1.1\t2\n","x\ty\n1\t2\n3\t4\n"]:
            with self.assertRaises((ValueError,TypeError)):
                parse_tsv(value,("x","y"),1)
        self.assertEqual(parse_tsv("x\ty\n-1\t2\n",("x","y"),1),[dict(x=-1,y=2)])
    def test_every_foundation_field_is_compared(self):
        row=dict.fromkeys(FIELDS,0)
        compare(row,row)
        for field in FIELDS:
            wrong=dict(row);wrong[field]=1
            with self.assertRaises(ValueError):
                compare(wrong,row)
    def test_reference_field_mapping_includes_minor_material_and_phase(self):
        row={"rawMaterial":1,"minorImbalance":2,"psqMG":3,"psqEG":4,"phaseUnits":30,"phase":24,
             "score":{"material":{"total":3},"position":{"pieceSquares":3}}}
        self.assertEqual(expected(row),dict(zip(FIELDS,(1,2,3,3,4,30,24,3))))
if __name__=="__main__":
    unittest.main()
