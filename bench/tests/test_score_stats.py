"""The scorer and the statistics, checked against hand-worked answers."""
import math
import random
import unittest

from lwbench import score, stats


class Scoring(unittest.TestCase):
    def test_sets(self):
        self.assertEqual(score.prf({"a", "b"}, frozenset({"a", "b"})), (1.0, 1.0, 1.0))
        p, r, f = score.prf({"a", "b", "c", "d"}, frozenset({"a", "b"}))
        self.assertEqual((p, r), (0.5, 1.0))
        self.assertAlmostEqual(f, 2 / 3)
        self.assertEqual(score.prf(set(), frozenset({"a"})), (0.0, 0.0, 0.0))

    def test_both_empty_is_right(self):
        self.assertEqual(score.prf(frozenset(), frozenset()), (1.0, 1.0, 1.0))

    def test_names_ignore_case(self):
        self.assertEqual(score.prf({"Vel Harrow"}, frozenset({"vel harrow"}))[2], 1.0)

    def test_failed_run_scores_zero(self):
        self.assertEqual(score.prf(None, frozenset({"a"}))[2], 0.0)

    def test_numbers(self):
        self.assertEqual(score.prf(3, 3)[2], 1.0)
        self.assertEqual(score.prf(4, 3)[2], 0.0)
        self.assertEqual(score.prf(None, 3)[2], 0.0)

    def test_fallback_tokens(self):
        self.assertEqual(score.Tokens("none").count(["abcd", "abcde", ""]), [1, 2, 0])


class Stats(unittest.TestCase):
    def test_median(self):
        self.assertEqual(stats.median([3, 1, 2]), 2)
        self.assertEqual(stats.median([4, 1, 2, 3]), 2.5)
        self.assertTrue(math.isnan(stats.median([])))

    def test_geomean(self):
        self.assertAlmostEqual(stats.geomean([1, 100]), 10)

    def test_bootstrap_brackets_the_median(self):
        xs = list(range(1, 101))
        lo, hi = stats.bootstrap(xs, seed=1)
        self.assertLess(lo, 50.5)
        self.assertGreater(hi, 50.5)
        self.assertEqual(stats.bootstrap([5] * 10), (5, 5))

    def test_bootstrap_is_seeded(self):
        xs = [random.Random(2).random() for _ in range(30)]
        self.assertEqual(stats.bootstrap(xs, seed=3), stats.bootstrap(xs, seed=3))

    def test_wilcoxon_hand_worked(self):
        # Differences 1..10, all positive: W+ = 55, mu = 27.5, var = 96.25,
        # z = (55 - 27.5 - 0.5) / sqrt(96.25) = 2.752. Of the 1,024 ways of signing them one is as high and
        # one as low, so the exact two-sided p is 2 / 1024.
        w, z, p, n = stats.wilcoxon(list(range(1, 11)), [0] * 10)
        self.assertEqual((w, n), (55, 10))
        self.assertAlmostEqual(z, 27 / math.sqrt(96.25), places=6)
        self.assertAlmostEqual(p, 2 / 1024)

    def test_wilcoxon_many_pairs_uses_the_normal_curve(self):
        # Differences 1..60, all positive: W+ = 1,830, mu = 915, var = 18,452.5.
        _, z, p, n = stats.wilcoxon(list(range(1, 61)), [0] * 60)
        self.assertEqual(n, 60)
        self.assertAlmostEqual(z, 914.5 / math.sqrt(18452.5), places=6)
        self.assertLess(p, 1e-10)

    def test_wilcoxon_ties_and_zeros(self):
        # Zeros dropped; |d| = 1,1,2 ranked 1.5,1.5,3; signs +,-,+ so W+ = 4.5.
        w, z, p, n = stats.wilcoxon([1, 0, 2, 5], [0, 1, 0, 5])
        self.assertEqual((w, n), (4.5, 3))

    def test_wilcoxon_no_difference(self):
        self.assertEqual(stats.wilcoxon([1, 2], [1, 2])[2], 1.0)

    def test_symmetric(self):
        a = [random.Random(i).random() for i in range(20)]
        b = [random.Random(i + 100).random() for i in range(20)]
        self.assertAlmostEqual(stats.wilcoxon(a, b)[2], stats.wilcoxon(b, a)[2])

    def test_slope(self):
        self.assertAlmostEqual(stats.slope([10, 100, 1000], [2, 20, 200]), 1.0)
        self.assertAlmostEqual(stats.slope([10, 100], [1, 100]), 2.0)


if __name__ == "__main__":
    unittest.main()
