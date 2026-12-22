"""Cuts the few static Inter files the interface and the objects need out of the variable
font that ships with Blender. Run with plain Python (needs fonttools and brotli):

    python art/fonts.py
"""
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

SOURCE = Path(r"C:\Program Files\Blender Foundation\Blender 5.2\5.2\datafiles\fonts\Inter.woff2")
TARGET = Path(__file__).resolve().parents[1] / "assets" / "fonts"

# file name, optical size (14 text .. 32 display), weight
CUTS = [
    ("Inter-Regular.ttf", 14, 400),
    ("Inter-Medium.ttf", 14, 500),
    ("InterDisplay-Light.ttf", 32, 300),
]
# Latin with accents (song titles and names), punctuation, arrows and a few symbols.
RANGES = [(0x20, 0x7E), (0xA0, 0x17F), (0x218, 0x21B), (0x2010, 0x2027), (0x2030, 0x203A),
          (0x20AC, 0x20AC), (0x2122, 0x2122), (0x2190, 0x2193), (0x2212, 0x2212), (0x266D, 0x266F),
          (0x2715, 0x2715), (0x1E9E, 0x1E9E)]


def main():
    TARGET.mkdir(parents=True, exist_ok=True)
    for name, opsz, wght in CUTS:
        font = TTFont(SOURCE)
        font = instantiateVariableFont(font, {"opsz": opsz, "wght": wght}, updateFontNames=False)
        options = subset.Options()
        options.layout_features = ["kern", "mark", "mkmk", "ccmp", "locl", "tnum", "case", "calt", "liga"]
        options.name_IDs = ["*"]
        cutter = subset.Subsetter(options)
        cutter.populate(unicodes=[c for a, b in RANGES for c in range(a, b + 1)])
        cutter.subset(font)
        family, style = name.removesuffix(".ttf").split("-")
        family = "Inter Display" if family == "InterDisplay" else "Inter"
        table = font["name"]
        for name_id, text in {1: f"{family} {style}", 2: "Regular", 3: f"Ampwright cut; {name}",
                              4: f"{family} {style}", 6: name.removesuffix(".ttf"),
                              16: family, 17: style}.items():
            table.setName(text, name_id, 3, 1, 0x409)
        font.flavor = None
        font.save(TARGET / name)
        print(name, (TARGET / name).stat().st_size, "bytes")


if __name__ == "__main__":
    main()
