"""Regression check: on small vaults of every profile, the Lorewright arm answers every task
exactly, and the link-aware grep arm does too (it is meant as a fair baseline). Needs the CLI:
built in this workspace (target/release or target/debug) or named by $LOREWRIGHT; skipped
without it."""
import tempfile
import unittest
from pathlib import Path

from lwbench import arms, score, tasks, worldgen
from lwbench.profiles import PROFILES

EXE = arms.lorewright_exe()


@unittest.skipUnless(EXE, "no lorewright CLI built")
class Arms(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.cases = []
        for prof in PROFILES:
            root = Path(cls.tmp.name) / prof
            t = worldgen.write(worldgen.build(prof, 11, 120), root)
            cls.cases.append((prof, root, tasks.make(t, 2, 11)))

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def check(self, make):
        for prof, root, ts in self.cases:
            arm = make(root)
            for task in ts:
                r = arm.run(task)
                with self.subTest(profile=prof, family=task.family, args=task.args):
                    self.assertIsNone(r.failed)
                    self.assertEqual(score.prf(r.answer, task.answer)[2], 1.0,
                                     f"got {r.answer!r}, want {task.answer!r}")

    def test_lorewright_is_exact(self):
        self.check(lambda root: arms.Lorewright(root, EXE))

    def test_lorewright_text_is_exact(self):
        self.check(lambda root: arms.LorewrightText(root, EXE))

    def test_link_aware_grep_is_exact(self):
        self.check(arms.Grep)

    def test_every_family_is_covered(self):
        for prof, _, ts in self.cases:
            self.assertEqual({t.family for t in ts}, set(tasks.FAMILIES), prof)

    def test_transcript_shows_the_short_name(self):
        prof, root, ts = self.cases[0]
        r = arms.Lorewright(root, EXE).run(ts[0])
        self.assertTrue(r.calls[0].cmd.startswith("lorewright "), r.calls[0].cmd)


if __name__ == "__main__":
    unittest.main()
