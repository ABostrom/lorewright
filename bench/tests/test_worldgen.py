"""The generator: same seed, same vault; the truth agrees with the notes it describes."""
import json
import re
import tempfile
import unittest
from pathlib import Path

from lwbench import worldgen
from lwbench.profiles import PROFILES

LINK = re.compile(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]")


def files(root: Path):
    return {str(p.relative_to(root)): p.read_bytes() for p in sorted(root.rglob("*")) if p.is_file()}


class Determinism(unittest.TestCase):
    def test_same_seed_same_bytes(self):
        for prof in PROFILES:
            with tempfile.TemporaryDirectory() as a, tempfile.TemporaryDirectory() as b:
                worldgen.write(worldgen.build(prof, 7, 120), Path(a) / "v")
                worldgen.write(worldgen.build(prof, 7, 120), Path(b) / "v")
                self.assertEqual(files(Path(a) / "v"), files(Path(b) / "v"), prof)

    def test_other_seed_other_world(self):
        a = worldgen.build("code-docs", 1, 120)
        b = worldgen.build("code-docs", 2, 120)
        self.assertNotEqual(sorted(a.notes), sorted(b.notes))


class Truth(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.vaults = {}
        for prof in PROFILES:
            root = Path(cls.tmp.name) / prof
            cls.vaults[prof] = (root, worldgen.write(worldgen.build(prof, 3, 300), root))

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def notes(self, root):
        return {p.stem: p.read_text(encoding="utf-8") for p in (root / "docs").rglob("*.md")}

    def test_every_note_is_written_once(self):
        for prof, (root, t) in self.vaults.items():
            on_disk = self.notes(root)
            self.assertEqual(set(on_disk), set(t["notes"]), prof)
            lower = [n.lower() for n in on_disk]
            self.assertEqual(len(lower), len(set(lower)), f"{prof}: names must be unique in any case")

    def test_size_is_near_what_was_asked(self):
        for prof, (_, t) in self.vaults.items():
            self.assertTrue(250 <= len(t["notes"]) <= 360, (prof, len(t["notes"])))

    def test_refs_match_the_links_in_the_files(self):
        """Read every link back from disk, resolve by name in any case (not by alias), and the
        backlinks must be exactly the truth's refs."""
        for prof, (root, t) in self.vaults.items():
            texts = self.notes(root)
            lower = {n.lower(): n for n in texts}
            refs = {}
            for src, text in texts.items():
                for m in LINK.finditer(text):
                    dst = lower.get(m.group(1).lower())
                    if dst and dst != src:
                        refs.setdefault(dst, set()).add(src)
            self.assertEqual({k: sorted(v) for k, v in refs.items()}, t["refs"], prof)

    def test_missing_are_links_with_no_note(self):
        for prof, (root, t) in self.vaults.items():
            texts = self.notes(root)
            lower = {n.lower() for n in texts}
            targets = {m.group(1) for x in texts.values() for m in LINK.finditer(x)}
            self.assertEqual(sorted(x for x in targets if x.lower() not in lower), t["missing"], prof)

    def test_alias_links_name_the_note(self):
        """Obsidian writes an alias link as [[Name|Alias]]; a bare [[Alias]] would be unwritten."""
        for prof, (root, t) in self.vaults.items():
            aliases = {a.lower() for d in t["notes"].values() for a in d["aliases"]}
            for text in self.notes(root).values():
                for m in LINK.finditer(text):
                    if m.group(1).lower() in aliases:
                        self.assertIn(m.group(1).lower(), {n.lower() for n in t["notes"]}, prof)

    def test_unlinked_mentions_are_in_the_text_without_a_link(self):
        for prof, (root, t) in self.vaults.items():
            texts = self.notes(root)
            for target, srcs in t["unlinked"].items():
                for s in srcs:
                    body = LINK.sub("", texts[s].split("\n---\n", 1)[1])
                    self.assertRegex(body, r"(?<!\w)" + re.escape(target) + r"(?!\w)", (prof, target, s))

    def test_phrases_are_where_the_truth_says(self):
        for prof, (root, t) in self.vaults.items():
            texts = self.notes(root)
            for p, srcs in t["phrases"].items():
                self.assertEqual(sorted(n for n, x in texts.items() if p.lower() in x.lower()), srcs, (prof, p))

    def test_inverse_fields_agree(self):
        for prof, (_, t) in self.vaults.items():
            for src, f, dst, _, _, inv in PROFILES[prof]["links"]:
                if not inv:
                    continue
                for n, d in t["notes"].items():
                    if d["kind"] != src:
                        continue
                    v = d["fields"].get(f) or []
                    for x in (v if isinstance(v, list) else [v]):
                        self.assertIn(n, t["notes"][x]["fields"].get(inv, []), (prof, n, f, x))

    def test_truth_file_is_written(self):
        for prof, (root, t) in self.vaults.items():
            self.assertEqual(json.loads((root / "truth.json").read_text()), json.loads(json.dumps(t)))


if __name__ == "__main__":
    unittest.main()
