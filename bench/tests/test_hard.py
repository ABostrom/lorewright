"""The hard set: its answers agree with a second reader that shares no code with the generator, and
every method can answer the hard set's extra kinds of question when the notes are tidy (so what a
method gets wrong there comes from the traps, not from a fault in how it asks)."""
import json
import random
import tempfile
import unittest
from pathlib import Path

try:
    import yaml  # noqa: F401
    from lwbench import reference
except ImportError:
    reference = None
from lwbench import archive, arms, hard, score, tasks, trial, worldgen
from lwbench.profiles import PROFILES

EXE = arms.lorewright_exe()


@unittest.skipUnless(reference, "PyYAML not installed")
class HardSet(unittest.TestCase):
    def test_the_files_give_the_answers(self):
        with tempfile.TemporaryDirectory() as tmp:
            for prof in PROFILES:
                d = Path(tmp) / prof
                hard.write(prof, 11, 300, d, prof)
                self.assertEqual(reference.check(d), [])

    def test_the_written_cases_give_their_answers(self):
        with tempfile.TemporaryDirectory() as tmp:
            archive.build_cases(Path(tmp), log=lambda *_: None)
            for d in trial.folders(Path(tmp)):
                self.assertEqual(reference.check(d), [])

    def test_your_own_tool_can_be_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            archive.build_cases(Path(tmp), log=lambda *_: None)
            d = Path(tmp) / "Cases" / "harbour-bell"
            q = trial.questions(d)[0]
            right, _ = trial.Command("cat > /dev/null; echo '" + json.dumps({"answer": q["answer"]}) + "'")(d / "vault", q)
            wrong, _ = trial.Command("echo nonsense")(d / "vault", q)
            self.assertEqual((right["f1"], right["warned"], wrong["f1"], wrong["warned"]), (1.0, False, 0.0, True))

    def test_same_seed_same_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp) / "a", Path(tmp) / "b"
            for d in (a, b):
                hard.write("code-docs", 5, 300, d, "x")
            files = lambda d: {p.relative_to(d): p.read_bytes() for p in d.rglob("*") if p.is_file()}
            self.assertEqual(files(a), files(b))

    def test_every_trap_has_a_rule_and_a_question(self):
        h = hard.Hard("fantasy-wiki", 3, 300).build()
        self.assertEqual({q["trap"] for q in h.questions}, set(hard.RULES))
        self.assertEqual({q["family"] for q in h.questions}, set(hard.FAMILIES))

    def test_methods_answer_the_extra_families_on_tidy_notes(self):
        made = {"grep": arms.Grep, "one-off": arms.OneOff, "saved-script": arms.SavedScript}
        if EXE:
            made["lorewright"] = lambda root: arms.Lorewright(root, EXE)
        with tempfile.TemporaryDirectory() as tmp:
            for prof in PROFILES:
                root = Path(tmp) / prof
                t = worldgen.write(worldgen.build(prof, 11, 120), root)
                v = reference.Vault(root)
                rng = random.Random(prof)
                fk, f1, f2 = t["spec"]["filter"]
                qs = [("orphans", {}), ("unset", {"kind": fk, "field": f2})]
                hubs = sorted((n for n in v.notes), key=lambda n: -len(v.refs(n.name)))[:6]
                qs += [("common", {"a": a.name, "b": b.name}) for a, b in zip(hubs, hubs[1:])]
                for n in rng.sample(v.notes, 30):
                    f = next((f for f in n.links if n.links[f]), None)
                    if f and v.field(n, f):
                        g = next((g for x in v.field(n, f) for g in x.links if x.links[g]), None)
                        qs += [("chain", {"note": n.name, "fields": [f, g]})] if g else []
                for name, make in made.items():
                    arm = make(root)
                    for family, args in qs:
                        want = v.answer({"family": family, "args": args})
                        r = arm.run(tasks.Task(family, "", args, want))
                        with self.subTest(method=name, profile=prof, family=family, args=args):
                            self.assertEqual(score.prf(r.answer, want)[2], 1.0, f"{r.failed} {r.answer} want {want}")


if __name__ == "__main__":
    unittest.main()
