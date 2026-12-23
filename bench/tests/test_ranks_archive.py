import tempfile
import unittest
from pathlib import Path

from lwbench import archive, ranks


class Ranks(unittest.TestCase):
    def test_ties_share_the_mean_rank(self):
        self.assertEqual(ranks.rank([1.0, 1.0, 0.5, 0.2], higher_better=True), [1.5, 1.5, 3.0, 4.0])
        self.assertEqual(ranks.rank([10, 30, 20], higher_better=False), [1.0, 3.0, 2.0])

    def test_friedman_and_critical_difference(self):
        # One method always best, one always worst: average ranks 1, 2, 3; CD for k=3, n=10.
        table = [{"a": 3, "b": 2, "c": 1} for _ in range(10)]
        avg, chi2, ff, cd, n = ranks.friedman(table, ["a", "b", "c"], higher_better=True)
        self.assertEqual(avg, {"a": 1.0, "b": 2.0, "c": 3.0})
        self.assertAlmostEqual(chi2, 20.0)
        self.assertAlmostEqual(cd, 2.343 * (3 * 4 / 60) ** 0.5)
        order, cl = ranks.cliques(avg, cd)
        self.assertEqual(order, ["a", "b", "c"])
        self.assertEqual(cl, [(0, 1), (1, 2)])  # neighbours differ by 1 < CD 1.048; a and c by 2
        _, cl = ranks.cliques(avg, 0.5)
        self.assertEqual(cl, [])

    def test_win_draw_loss(self):
        table = [{"x": 1, "y": 0}, {"x": 1, "y": 1}, {"x": 0, "y": 1}, {"x": 1, "y": 0}]
        self.assertEqual(ranks.win_draw_loss(table, "x", "y", higher_better=True), (2, 1, 1))


class Archive(unittest.TestCase):
    def test_names_and_rebuilds_byte_for_byte(self):
        self.assertEqual(archive.dataset_name("product-support", 1000), "ProductSupport1000")
        with tempfile.TemporaryDirectory() as a, tempfile.TemporaryDirectory() as b:
            ra = archive.build(Path(a), ["team-wiki"], [120], [1], log=lambda *_: None)
            rb = archive.build(Path(b), ["team-wiki"], [120], [1], log=lambda *_: None)
            self.assertEqual(ra[0]["sha256"], rb[0]["sha256"])
            q = (Path(a) / "TeamWiki120" / "TeamWiki120_1" / "questions.jsonl").read_text().splitlines()
            self.assertEqual(len(q), ra[0]["questions"])


if __name__ == "__main__":
    unittest.main()
