import unittest
from verify_opening_variety import check
from verify_coach2_uci import INFO

class OpeningGateTests(unittest.TestCase):
    def test_book_requires_every_line_and_only_released_choices(self):
        lines=["info string OpeningVariety move (no search)","info depth 1 score cp 0 nodes 1 pv e2e4","bestmove e2e4"]
        row=dict(book=True,outcomes=[lines])
        self.assertIsNone(check(row,lines))
        for got in [lines[1:],lines+["info string x"],[lines[0],lines[1].replace("nodes 1","nodes 2"),lines[2]],
                    [lines[0],lines[1],"bestmove d2d4"]]:
            self.assertIsNotNone(check(row,got))
    def test_search_fallthrough_is_not_misclassified_as_book(self):
        lines=["info depth 1 score cp 0 nodes 20 pv e2e4","bestmove e2e4"]
        row=dict(id="search",book=False,searched=True,legal=["e2e4"],outcomes=[lines])
        self.assertIsNone(check(row,lines))
        self.assertIsNotNone(check(row,["info string OpeningVariety move (no search)"]+lines))
        self.assertIsNotNone(check(row,[lines[0],"bestmove d2d4"]))
    def test_unsupported_and_error_lines_stay_exact(self):
        row=dict(book=False,searched=False,outcomes=[["info string unsupported","bestmove 0000"]])
        self.assertIsNone(check(row,row["outcomes"][0]))
        self.assertIsNotNone(check(row,["bestmove 0000"]))
if __name__=="__main__":unittest.main()
