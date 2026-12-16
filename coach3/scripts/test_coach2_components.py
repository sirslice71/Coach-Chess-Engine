import unittest
from verify_coach2_components import EXTRA,MOBILITY,wanted
from verify_coach2_foundation import FIELDS,compare
class ComponentGateTests(unittest.TestCase):
    def test_every_new_component_has_a_distinct_reference_field(self):
        row={"whiteMaterial":10,"blackMaterial":9,"rawMaterial":1,"minorImbalance":2,
             "psqMG":4,"psqEG":5,"phaseUnits":6,"phase":6,
             "score":{"material":{"total":3},"position":{"pieceSquares":7,"bishopPair":15},
                      "king":{"castled":11,"pawnShield":12,"safety":13,"mopUp":14,"total":39},
                      "mobility":{"knights":16,"bishops":17,"rooks":18,"queens":19,"total":70}}}
        result=wanted(row)
        self.assertEqual(set(result),set(FIELDS+EXTRA+MOBILITY))
        self.assertEqual([result[key] for key in EXTRA],[10,9,11,12,13,14,39,15])
        self.assertEqual([result[key] for key in MOBILITY],[16,17,18,19,70])
        for field in FIELDS+EXTRA+MOBILITY:
            changed=dict(result);changed[field]+=1
            with self.assertRaises(ValueError):compare(changed,result)
if __name__=="__main__":unittest.main()
