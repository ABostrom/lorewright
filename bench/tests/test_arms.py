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

    def test_a_script_that_calls_lorewright_is_exact(self):
        self.check(lambda root: arms.LorewrightScript(root, EXE))

    def test_every_family_is_covered(self):
        for prof, _, ts in self.cases:
            self.assertEqual({t.family for t in ts}, set(tasks.FAMILIES), prof)

    def test_transcript_shows_the_short_name(self):
        prof, root, ts = self.cases[0]
        r = arms.Lorewright(root, EXE).run(ts[0])
        self.assertTrue(r.calls[0].cmd.startswith("lorewright "), r.calls[0].cmd)


@unittest.skipUnless(arms.talon_exe(), "talon not installed")
class TalonArm(unittest.TestCase):
    """The talon arm runs on every profile; on the field questions its `meta` command answers,
    it is exact, so its misses elsewhere are talon's graph (body links only), not the arm."""

    def test_talon_runs_and_answers_field_questions(self):
        with tempfile.TemporaryDirectory() as tmp:
            for prof in PROFILES:
                root = Path(tmp) / prof
                t = worldgen.write(worldgen.build(prof, 11, 120), root)
                arm = arms.Talon(root, arms.talon_exe())
                for task in tasks.make(t, 2, 11):
                    r = arm.run(task)
                    with self.subTest(profile=prof, family=task.family, args=task.args):
                        self.assertIsNone(r.failed)
                        if task.family in ("lookup", "filter", "ancestors"):
                            self.assertEqual(score.prf(r.answer, task.answer)[2], 1.0)


@unittest.skipUnless(arms.obsidiantools_python(), "obsidiantools not installed")
class ObsidianToolsArm(unittest.TestCase):
    """As for talon: exact on what needs no graph; its graph too holds only the links in the text."""

    def test_obsidiantools_runs_and_answers_field_questions(self):
        with tempfile.TemporaryDirectory() as tmp:
            for prof in PROFILES:
                root = Path(tmp) / prof
                t = worldgen.write(worldgen.build(prof, 11, 120), root)
                arm = arms.make("obsidiantools", root, None)
                for task in tasks.make(t, 2, 11):
                    r = arm.run(task)
                    with self.subTest(profile=prof, family=task.family, args=task.args):
                        if task.family == "unlinked":
                            self.assertTrue(r.failed.startswith("NotImplementedError"))
                            continue
                        self.assertIsNone(r.failed)
                        if task.family in ("lookup", "filter", "ancestors"):
                            self.assertEqual(score.prf(r.answer, task.answer)[2], 1.0)


if __name__ == "__main__":
    unittest.main()
