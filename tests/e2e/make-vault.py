#!/usr/bin/env python3
"""Write the end-to-end test vault: a small invented world with every kind of thing the tests
touch (places on a map, dated events, people, a handout, a generator pack).

    python tests/e2e/make-vault.py <out>          # needs Pillow, for the map picture

It is rebuilt fresh for every run, so tests can edit it freely. Everything is fixed (no dates
from the clock, no randomness), so screenshots stay the same from run to run.
"""
import json, shutil, sys
from pathlib import Path

out = Path(sys.argv[1])
here = Path(__file__).parent
if out.exists():
    shutil.rmtree(out)
shutil.copytree(here / "types", out / ".types")


def note(rel, fm, body):
    p = out / "docs" / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    lines = ["---"]
    for k, v in fm.items():
        if isinstance(v, list):
            lines.append(f"{k}:" if v else f"{k}: []")
            lines += [f'  - "{x}"' for x in v]
        else:
            lines.append(f"{k}: {v}")
    lines.append("---")
    p.write_text("\n".join(lines) + "\n" + body.strip() + "\n", encoding="utf-8")


day = "2026-01-01"
base = {"status": "draft", "created": day, "updated": day}
note("Geography/Aldmark.md", {"components": "[continent]", **base,
     "provinces": ["[[Fenwold]]"], "cities": ["[[Greyvale]]", "[[Millford]]"], "rivers": ["[[Greywater]]"],
     "mountains": [], "features": []},
     "# Aldmark\n\nA cold land of fens and slow rivers.")
note("Geography/Fenwold.md", {"components": "[region]", **base, "continent": '"[[Aldmark]]"',
     "controlled_by": '"[[The Reeves]]"', "settlements": ["[[Greyvale]]", "[[Millford]]"], "features": []},
     "# Fenwold\n\nWet country between the hills and the sea. [[Greyvale]] is its market.")
note("Geography/Greyvale.md", {"components": "[settlement]", **base, "continent": '"[[Aldmark]]"',
     "province": '"[[Fenwold]]"', "controlled_by": '"[[The Reeves]]"', "size": "town", "economy": "trade"},
     "# Greyvale\n\nA market town on the [[Greywater]], ruled by [[The Reeves]].\n\n"
     "> [!warning] Behind the screen\n> The reeve skims the tolls.")
note("Geography/Millford.md", {"components": "[settlement]", **base, "continent": '"[[Aldmark]]"',
     "province": '"[[Fenwold]]"', "size": "village", "economy": "milling"},
     "# Millford\n\nThree mills and a ford, downriver of [[Greyvale]].")
note("Geography/Greywater.md", {"components": "[waterway]", **base, "kind": "river", "continent": '"[[Aldmark]]"'},
     "# Greywater\n\nSlow and brown.")
note("Societies/The Reeves.md", {"components": "[faction]", **base, "scale": "order",
     "leadership": ["[[Edda Marrow]]"], "seats_of_power": ["[[Greyvale]]"]},
     "# The Reeves\n\nThe elected keepers of the Fenwold's law.")
note("Societies/Edda Marrow.md", {"components": "[character]", **base, "affiliation": ["[[The Reeves]]"],
     "location": '"[[Greyvale]]"', "gender": "female", "born": "60", "died": "131"},
     "# Edda Marrow\n\nFirst reeve of Greyvale.")
note("History/The First Age.md", {"components": "[era]", **base, "code": "1A",
     "aat-event-start-date": "0", "aat-event-end-date": "300"},
     "# The First Age\n\nWhen the fens were settled.")
note("History/The Founding of Greyvale.md", {"components": "[event]", **base, "date": "40",
     "location": '"[[Greyvale]]"', "era": '"[[The First Age]]"'},
     "# The Founding of Greyvale\n\nThe first market on the Greywater.")
note("History/The Long Frost.md", {"components": "[event]", **base, "date": "120", "end": "124",
     "era": '"[[The First Age]]"'},
     "# The Long Frost\n\nFour winters without a spring. [[Edda Marrow]] kept the granaries.")
note("Story/Frostfall/Handouts/A Letter from Edda.md", {"components": "[handout]", **base,
     "campaign": "Frostfall", "format": "letter", "from": '"[[Edda Marrow]]"', "reveals": ["[[Greyvale]]"]},
     "Sealed with grey wax.\n\n> [!quote] For the players\n> Friends,\n> the granaries at [[Greyvale]] are "
     "failing. Come before the river freezes.\n>\n> *Edda*")

# The world map: a plain painted picture, with the places on it.
try:
    from PIL import Image, ImageDraw
except ImportError:
    sys.exit("needs Pillow (pip install pillow)")
w, h = 800, 500
img = Image.new("RGB", (w, h), (64, 98, 140))
d = ImageDraw.Draw(img)
d.polygon([(80, 60), (700, 40), (740, 430), (120, 460)], fill=(122, 140, 96))
d.polygon([(200, 120), (520, 110), (540, 360), (220, 380)], fill=(108, 128, 84))
d.line([(260, 80), (330, 200), (360, 300), (420, 450)], fill=(64, 98, 140), width=6)
(out / "images" / "maps").mkdir(parents=True)
img.save(out / "images" / "maps" / "world.png")
(out / "maps").mkdir()
features = {
    "Greyvale": {"kind": "point", "at": [0.42, 0.42]},
    "Millford": {"kind": "point", "at": [0.47, 0.66]},
    "Greywater": {"kind": "line", "parts": [[[0.325, 0.16], [0.41, 0.4], [0.45, 0.6], [0.525, 0.9]]]},
    "Fenwold": {"kind": "area", "parts": [[[0.25, 0.24], [0.65, 0.22], [0.675, 0.72], [0.275, 0.76]]]},
    "Aldmark": {"kind": "area", "parts": [[[0.1, 0.12], [0.875, 0.08], [0.925, 0.86], [0.15, 0.92]]]},
}
(out / "maps" / "world.json").write_text(json.dumps(
    {"image": "../images/maps/world.png", "note": "Fractions of the image.", "features": features}, indent=2))

# A small generator pack: a villager, named from a tiny grammar.
lw = out / ".lorewright"
for sub in ("generators", "names", "pipelines"):
    (lw / sub).mkdir(parents=True, exist_ok=True)
(lw / "generators" / "villager.toml").write_text('''description = "Someone who lives in a settlement"
makes = ["character"]
context = false

[from.settlement]
location = "it"

[fields]
gender = { table = { male = 1, female = 1 } }
age = { range = [16, 70] }
importance = "minor"
name = { names = "fen", kind = "person", gender = "{gender}" }
''')
(lw / "names" / "fen.toml").write_text('''for = ["fen"]

[parts]
m = ["Aldo", "Bram", "Cole", "Dunstan", "Edric", "Fenn", "Garth", "Hob"]
f = ["Ada", "Bryn", "Cass", "Dell", "Elin", "Faye", "Greta", "Hild"]
fam = ["Reed", "Marsh", "Ford", "Mill", "Sedge", "Wade", "Heron", "Peat"]

[patterns]
"person.male" = ["{m} {fam}"]
"person.female" = ["{f} {fam}"]
person = ["{m} {fam}", "{f} {fam}"]
''')
(lw / "pipelines" / "household.toml").write_text('''description = "Two neighbours"

[[stage]]
id = "folk"
generator = "villager"
n = 2
''')
print(f"wrote {out}")
