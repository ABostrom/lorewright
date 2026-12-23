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

    def test_friedman_allows_for_ties(self):
        # Ranks per row: 1.5, 1.5, 3 (eight times) and 2, 2, 2 (twice). Without the correction chi2 would be 9.6;
        # the tied rows take the spread from 20 to 12, so it is 16.
        table = [{"a": 1, "b": 1, "c": 0}] * 8 + [{"a": 1, "b": 1, "c": 1}] * 2
        _, chi2, _, _, _ = ranks.friedman(table, ["a", "b", "c"], higher_better=True)
        self.assertAlmostEqual(chi2, 16.0)

    def test_pairs_are_tested_with_holm(self):
        # a beats b and c on all ten problems (exact p 2/1024 each); b and c always tie (p 1).
        table = [{"a": i + 2, "b": 1, "c": 1} for i in range(10)]
        ps = ranks.pairwise(table, ["a", "b", "c"])
        self.assertAlmostEqual(ps[("a", "b")], 3 * 2 / 1024)
        self.assertAlmostEqual(ps[("c", "a")], 3 * 2 / 1024)  # never below the one before it
        self.assertEqual(ps[("b", "c")], 1.0)
        self.assertEqual(ranks.alike({"a": 1.0, "b": 2.5, "c": 2.5}, ps), (["a", "b", "c"], [(1, 2)]))

    def test_resamples_are_averaged(self):
        rows = [{"profile": "p", "size": 1, "seed": s, "family": "refs", "arm": a, "f1": f}
                for s, a, f in [(1, "x", 1.0), (2, "x", 0.5), (1, "y", 0.0), (2, "y", 1.0)]]
        self.assertEqual(ranks.problems(rows, ["x", "y"], "f1"), {("p", 1, "refs"): {"x": 0.75, "y": 0.5}})
        self.assertEqual(len(ranks.problems(rows, ["x", "y"], "f1", resamples=True)), 2)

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

    def test_a_copy_is_checked_against_the_published_checksums(self):
        with tempfile.TemporaryDirectory() as tmp:
            archive.build(Path(tmp), ["team-wiki"], [200], [1], log=lambda *_: None)
            vault = Path(tmp) / "TeamWiki200" / "TeamWiki200_1" / "vault"
            (vault / "v.py").write_text("left by the saved script")
            self.assertEqual(archive.check(Path(tmp), log=lambda *_: None), [])
            note = next((vault / "docs").rglob("*.md"))
            note.write_text(note.read_text() + "x")
            self.assertEqual(archive.check(Path(tmp), log=lambda *_: None), ["TeamWiki200_1"])


if __name__ == "__main__":
    unittest.main()
