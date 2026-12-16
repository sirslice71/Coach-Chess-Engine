import unittest
from verify_coach2_components import ALWAYS_ZERO,CATEGORIES,EXTRA,FULL,MOBILITY,wanted,wanted_full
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
    def full_row(self):
        score={c:{} for c in CATEGORIES};value=1
        for path in FULL[1:]:
            head,_,tail=path.partition(".")
            if tail:score[head][tail]=value
            else:score[head]=value
            value+=1
        for path in ALWAYS_ZERO:
            head,tail=path.split(".");score[head][tail]=0
        return {"rawTotal":sum(score[c]["total"] for c in CATEGORIES),"score":score}
    def test_every_full_evaluation_leaf_is_compared(self):
        row=self.full_row();result=wanted_full(row)
        self.assertEqual(list(result),list(FULL))
        self.assertEqual(len(set(result.values())),len(FULL))
        for field in FULL:
            changed=dict(result);changed[field]+=1
            with self.assertRaises(ValueError):compare(changed,result)
    def test_full_reference_must_be_consistent(self):
        row=self.full_row();row["rawTotal"]+=1
        with self.assertRaises(ValueError):wanted_full(row)
        for path in ALWAYS_ZERO:
            row=self.full_row();head,tail=path.split(".");row["score"][head][tail]=5
            with self.assertRaises(ValueError):wanted_full(row)
if __name__=="__main__":unittest.main()
