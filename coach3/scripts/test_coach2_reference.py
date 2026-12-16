import copy
import math
import unittest
import chess
from validate_coach2_reference import leaves, replay, rounded_psq, validate_row, TABLES, SOURCE

class ReferenceValidationTests(unittest.TestCase):
    def fixture(self):
        board=chess.Board()
        score={name:{"total":0} for name in ("material","opening","position","king","pawns","mobility","tactics")}
        score["position"]["pieceSquares"]=0
        score.update(total=0,endgameScale=64)
        row={"source":SOURCE,"initialFen":board.fen(),"moves":[],"finalFen":board.fen(),
             "legalMoves":sorted(m.uci() for m in board.legal_moves),"sideToMove":"w",
             "scoreConvention":"white-relative centipawns","psqMG":0,"psqEG":0,"phaseUnits":24,
             "phase":24,"rawMaterial":0,"minorImbalance":0,"rawTotal":0,"score":score,"leaves":leaves(score)}
        parameters={"pieceValues":{str(k):v for k,v in enumerate((0,100,300,310,500,900,30000))},
                    "pst":{name:[0]*64 for pair in TABLES.values() for name in pair}}
        return row,parameters

    def test_accepts_consistent_material_phase_pst_and_legal_export(self):
        validate_row(*self.fixture())

    def test_rounding_half_away_from_zero_with_integer_numerators(self):
        for n,expected in [(0,0),(11,0),(12,1),(13,1),(36,2),(-11,0),(-12,-1),(-13,-1),(-36,-2)]:
            self.assertEqual(rounded_psq(n),expected)

    def test_rejects_numeric_leaf_bools_strings_and_nonfinite(self):
        for value in [True,"0",math.nan,math.inf,None,[]]:
            with self.assertRaises(ValueError):
                leaves({"x":value})

    def test_rejects_illegal_history_and_wrong_fen_or_move_set(self):
        original,_=self.fixture()
        for update in [{"moves":["e2e5"]},{"finalFen":original["finalFen"].replace(" w "," b ")},{"legalMoves":[]}]:
            row=copy.deepcopy(original);row.update(update)
            with self.assertRaises(ValueError):
                replay(row)

    def test_rejects_corrupted_reference_fields(self):
        for key,value in [("source","main"),("phase",23),("phaseUnits",23),("psqMG",1),
                          ("rawMaterial",1),("scoreConvention","side-to-move"),("minorImbalance",1),("rawTotal",1)]:
            row,parameters=self.fixture();row[key]=value
            with self.assertRaises(ValueError,msg=key):
                validate_row(row,parameters)

    def test_rejects_piece_square_or_scale_reconstruction_corruption(self):
        row,parameters=self.fixture()
        row["score"]["position"]["pieceSquares"]=1
        row["leaves"]=leaves(row["score"])
        with self.assertRaises(ValueError):
            validate_row(row,parameters)
        row,parameters=self.fixture()
        row["score"]["endgameScale"]=63;row["leaves"]=leaves(row["score"])
        with self.assertRaises(ValueError):
            validate_row(row,parameters)

if __name__=="__main__":
    unittest.main()
