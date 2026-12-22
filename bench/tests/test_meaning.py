import unittest

from lwbench import meaning as M


class Scores(unittest.TestCase):
    def test_first_place(self):
        s = M.scores(["A", "B"], {"A": 1}, "SciFact")
        self.assertEqual((s["hit1"], s["hit10"], s["mrr"], s["ndcg"]), (1.0, 1.0, 1.0, 1.0))

    def test_second_place_and_case(self):
        s = M.scores(["x", "a"], {"A": 1}, "SciFact")
        self.assertEqual((s["hit1"], s["hit10"], s["mrr"]), (0.0, 1.0, 0.5))
        self.assertAlmostEqual(s["ndcg"], 1 / 1.5849625007211562)

    def test_miss(self):
        s = M.scores([], {"A": 2}, "NFCorpus")
        self.assertEqual((s["hit10"], s["ndcg"]), (0.0, 0.0))

    def test_both_paragraphs(self):
        self.assertEqual(M.scores(["A", "c", "B"], {"A": 1, "B": 1}, "HotpotQA")["both10"], 1.0)
        self.assertEqual(M.scores(["A"], {"A": 1, "B": 1}, "HotpotQA")["both10"], 0.0)


class Names(unittest.TestCase):
    def test_unique_and_clean(self):
        used = set()
        self.assertEqual(M.note_name("A/B: c?", "1", used), "A B c")
        self.assertEqual(M.note_name("a b c", "2", used), "a b c (2)")
        self.assertEqual(M.note_name("", "3", used), "Document 3")

    def test_words(self):
        self.assertEqual(M.words("What is the role of RUNX1 in the cell?"), ["role", "runx1", "cell"])


if __name__ == "__main__":
    unittest.main()
