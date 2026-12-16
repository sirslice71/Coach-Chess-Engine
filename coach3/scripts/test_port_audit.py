import copy
import json
from pathlib import Path
import unittest
import chess
from validate_port_audit import environment, approved_case, flip_fen, flip_move, prepare

class PortAuditTests(unittest.TestCase):
    def test_only_declared_single_off_environments_are_permitted(self):
        self.assertEqual(environment({}),{})
        self.assertEqual(environment({"COACH_STOPPER_CAP":"0"}),{"COACH_STOPPER_CAP":"0"})
        for item in [[],{"COACH_STOPPER_CAP":"1"},{"COACH_SEE_PRUNING":"0"},{"COACH_STOPPER_CAP":"0","COACH_MINOR_IMBALANCE":"0"}]:
            with self.assertRaises(ValueError): environment(item)

    def test_bad_positive_positions_histories_and_final_fens_are_not_approved(self):
        for fen,moves,expected in [("7k/8/5QK1/8/8/8/8/8 w - - 0 1",[],None),
                                   (chess.STARTING_FEN,["e2e5"],None),(chess.STARTING_FEN,[],chess.STARTING_FEN.replace(" w "," b "))]:
            with self.assertRaises(ValueError):
                approved_case("x",fen,moves,{},"test","x",expected)

    def test_mirror_involution_and_underpromotion(self):
        fen="4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"
        self.assertEqual(flip_fen(flip_fen(fen)),fen)
        self.assertEqual(flip_move("a7b8n"),"a2b1n")

    def test_supplied_input_inventory_is_legal_except_declared_negative(self):
        root=Path(__file__).resolve().parents[1]/"reference-inputs"
        muse=json.loads((root/"muse-port1-cases.json").read_text())
        claude=json.loads((root/"claude-port1-fixtures.json").read_text())
        result=prepare(muse,claude)
        self.assertEqual(len(result["rows"]),167)
        self.assertEqual(len(result["rejected"]),1)
        with self.assertRaises(ValueError): prepare(muse[:-1],claude)

    def test_pinned_illegal_ep_is_not_a_repetition_distinction(self):
        board=chess.Board("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1")
        self.assertTrue(board.is_valid())
        self.assertFalse(board.has_legal_en_passant())
        for text in ["e1d1","a8b8","d1e1","b8a8"]*2:
            move=chess.Move.from_uci(text);self.assertIn(move,board.legal_moves);board.push(move)
        self.assertTrue(board.is_repetition(3))

if __name__=="__main__": unittest.main()
