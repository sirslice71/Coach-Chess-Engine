import unittest
from profile import category, summarize


class ProfileTests(unittest.TestCase):
    def test_inline_leaf_and_exclusive_nearest_category(self):
        report = summarize("""coach 1/1 123.00: 100 cpu-clock:u:
        abc memcpy+0x1 (libc.so)
        abd coach_engine::nnue::Network::update (engine)
        abe coach_engine::coach2_search::search::Search::negamax (engine)

coach 1/1 123.01: 300 cpu-clock:u:
        abc coach_nnue_kernels::avx2::dot+0x1 (engine)
        abd coach_engine::nnue::NnueStack::evaluate (engine)
""")
        self.assertEqual(report["samples"], 2)
        self.assertEqual(report["categories"][0]["percent"], 25)
        self.assertEqual(report["categories"][1]["percent"], 75)
        self.assertEqual(report["top10"][0]["percent"], 75)
        self.assertEqual(category("coach_engine::coach2_search::tt::Table::probe"), "TT")
        self.assertEqual(category("<coach_engine::nnue::Network>::update"), "NNUE accumulator")
        self.assertEqual(category("<cozy_chess::board::Board>::generate_moves_for"), "move generation")
        self.assertIsNone(category("some_other_function"))

    def test_refuse_empty_or_unrecognized_input(self):
        with self.assertRaises(RuntimeError):
            summarize("not perf output")

    def test_contiguous_headers_do_not_drop_samples(self):
        result = summarize("""coach 1/1 123.00: 100 cpu-clock:u:
coach 1/1 123.01: 300 cpu-clock:u:
        abc <coach_engine::nnue::Network>::update+0x1 (engine)
""")
        self.assertEqual(result["samples"], 2)
        self.assertEqual(result["sampledNanoseconds"], 400)


if __name__ == "__main__":
    unittest.main()
