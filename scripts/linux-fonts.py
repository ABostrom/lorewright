"""Cut the weights and slants of the app's fonts into files of their own, in assets/fonts/linux.

The app's text drawing on Linux reads only the regular weight of a font that has every weight in one
file, and doesn't slant one by itself, so bold and italic there looked like the rest. Run after
changing a font in assets/fonts, with Inter's italic from Google Fonts:

    pip install fonttools
    python3 scripts/linux-fonts.py "Inter-Italic[opsz,wght].ttf"
"""
import sys
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

FONTS = Path(__file__).parent.parent / "assets" / "fonts"
WEIGHTS = {"Regular": 400, "Medium": 500, "SemiBold": 600, "Bold": 700}


def cut(source, family, weights, others, italic=False):
    for name in weights:
        font = instancer.instantiateVariableFont(TTFont(source), {"wght": WEIGHTS[name], **others})
        style = f"{name} Italic".removeprefix("Regular ") if italic else name
        # One family with every style: 1 and 2 are the names for programs that know only four.
        basic = name in ("Regular", "Bold")
        for id, text in {
            1: family if basic else f"{family} {name}",
            2: style if basic else ("Italic" if italic else "Regular"),
            4: f"{family} {style}",
            6: f"{family}-{style.replace(' ', '')}",
            16: family,
            17: style,
        }.items():
            font["name"].setName(text, id, 3, 1, 0x409)
        font["OS/2"].usWeightClass = WEIGHTS[name]
        font.save(FONTS / "linux" / f"{family}-{style.replace(' ', '')}.ttf")


heavier = ["Medium", "SemiBold", "Bold"]
cut(FONTS / "Inter.ttf", "Inter", heavier, {"opsz": 14})
cut(FONTS / "Cinzel.ttf", "Cinzel", heavier, {})
cut(sys.argv[1], "Inter", ["Regular", "Bold"], {"opsz": 14}, italic=True)
