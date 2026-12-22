"""Pickups for the picker, hung on the wall like small reliefs. All in the same scale."""
import math

import numpy as np

from aw import mats
from aw.geo import box, cut, lathe, plate, prism

W, H, D = 270, 130, 22
MID = H / 2
STRINGS = [(k - 2.5) * 34 for k in range(6)]


def steel():
    return mats.metal("steel", (0.62, 0.62, 0.63), 0.17)


def black():
    return mats.plain("bobbin", (0.014, 0.014, 0.015), 0.38)


def cream():
    return mats.lacquer("resin", (0.62, 0.56, 0.42), 0.35, 0.4)


def bar(w, h, r, mat, y0=0.0, y1=D, z=MID, edge=2.5, name="bar"):
    return prism(plate(-w / 2, w / 2, z - h / 2, z + h / 2, min(r, h / 2 - 0.05)), y0, y1, mat, r=edge, segments=5, name=name)


def studs(z, mat, r=6.0, y=0.0, rise=1.6, slot=False):
    for x in STRINGS:
        stud = lathe([(0, -4), (r, -4), (r, rise, 0.7), (0, rise + 0.3)], mat, "Y", 64, "stud")
        stud.location = (x / 100, y / 100, z / 100)
        if slot:
            box(x - r + 0.6, x + r - 0.6, y - rise - 0.5, y - rise + 0.4, z - 0.9, z + 0.9,
                mats.plain("void", (0.004, 0.004, 0.004), 0.9), r=0, name="slot")


def done():
    return {"body": (W, H, D), "controls": [], "hung": True}


def single_coil(on):
    bar(236, 58, 29, mats.lacquer("shell", (0.60, 0.60, 0.585), 0.35, 0.6))
    studs(MID, steel())
    return done()


def single_coil_hot(on):
    bar(236, 58, 29, black())
    studs(MID, mats.metal("gold", (0.80, 0.52, 0.20), 0.22), 8.2, rise=3)
    return done()


def single_coil_stacked(on):
    white = mats.lacquer("shell", (0.60, 0.60, 0.585), 0.35, 0.6)
    bar(252, 78, 39, black(), 12, D)
    bar(236, 60, 30, white, 5, 12)
    bar(212, 38, 19, black(), 0, 5, edge=1.5)
    studs(MID, steel(), 5)
    return done()


def p90(on):
    bar(246, 104, 16, cream(), edge=6)
    studs(MID, steel(), 6.5, slot=True)
    return done()


def two_coils(first, second, ring=None):
    bar(256, 122, 8, ring or mats.brushed("sheet", (0.66, 0.665, 0.67), 0.22, 0.75), 12, D, edge=1.2, name="base")
    for z, mat in ((MID + 27, first), (MID - 27, second)):
        bar(238, 50, 25, mat, 0, 13, z)


def humbucker(on):
    two_coils(black(), black())
    studs(MID + 27, steel(), 6)
    studs(MID - 27, steel(), 6, slot=True)
    return done()


def humbucker_hot(on):
    two_coils(cream(), black())
    for z in (MID + 27, MID - 27):
        box(-104, 104, -3, 4, z - 3.4, z + 3.4, steel(), r=1, name="blade")
    return done()


def humbucker_active(on):
    bar(250, 116, 13, mats.powder("black", (0.013, 0.013, 0.014), 0.42), edge=5)
    lamp = lathe([(0, 0), (4, 0), (4, 0.8, 0.3), (0, 0.9)], mats.metal("gold", (0.80, 0.52, 0.20), 0.22), "Y", 48, "dot")
    lamp.location = (0, 0, MID / 100)
    return done()


def humbucker_mini(on):
    bar(230, 92, 8, black(), 12, D, edge=1.5)
    cover = bar(206, 70, 7, mats.brushed("nickel", (0.66, 0.63, 0.58), 0.20, 0.5), 0, 13, edge=3)
    cut(cover, box(-92, 92, -10, 3, MID - 5, MID + 5, black(), r=0, name="slot"))
    box(-92, 92, 2, 4, MID - 5, MID + 5, black(), r=0, name="floor")
    return done()


def split_coil(on):
    """One coil is there, the other only as an outline: switched off."""
    bar(256, 122, 8, mats.brushed("sheet", (0.66, 0.665, 0.67), 0.22, 0.75), 12, D, edge=1.2, name="base")
    bar(238, 50, 25, black(), 0, 13, MID + 27)
    studs(MID + 27, steel(), 6)
    hollow = bar(238, 50, 25, black(), 6, 13, MID - 27, edge=0.8)
    cut(hollow, prism(plate(-114, 114, MID - 47, MID - 7, 19.9), -10, 40, black(), r=0, name="inside"))
    return done()


def filtertron(on):
    bar(250, 118, 6, black(), 10, D, edge=1.2)
    cover = bar(230, 98, 5, mats.brushed("sheet", (0.66, 0.665, 0.67), 0.22, 0.75), 0, 12, edge=2)
    for z in (MID + 22, MID - 22):
        cut(cover, prism(plate(-103, 103, z - 13, z + 13, 4), -10, 5, black(), r=0, name="window"))
        box(-104, 104, 4, 6, z - 14, z + 14, black(), r=0, name="floor")
        studs(z, steel(), 10.5, 3, 3.4, slot=True)
    return done()


def lipstick(on):
    s = mats.metal("chrome", (0.70, 0.705, 0.71), 0.10)
    r = 27
    tube = lathe([(0, -121), (12, -121, 6), (r, -108, 12), (r, 108, 12), (12, 121, 6), (0, 121)], s, "Z", 160, "tube", fillet=10)
    tube.rotation_euler = (0, math.pi / 2, 0)
    tube.location = (0, 0.12, MID / 100)
    for x in (-70, 70):
        band = lathe([(r - 1, -1), (r + 0.35, -1), (r + 0.35, 1), (r - 1, 1)], black(), "Z", 160, "seam")
        band.rotation_euler = (0, math.pi / 2, 0)
        band.location = (x / 100, 0.12, MID / 100)
    return done()


def gold_foil(on):
    ring = bar(250, 100, 14, mats.brushed("sheet", (0.66, 0.665, 0.67), 0.22, 0.75), 0, D, edge=3)
    cut(ring, prism(plate(-109, 109, MID - 34, MID + 34, 6), -10, 9, black(), r=0, name="window"))
    foil = mats.Shader("foil", (0.80, 0.50, 0.16), 0.26, 1.0)
    crumple = foil.noise(foil.coords((1, 1, 1)), 7, 3, 0.55, 0.6)
    foil.set("Normal", foil.bump(crumple, 4.5, 0.6))
    prism(plate(-109, 109, MID - 34, MID + 34, 6), 7, 9, foil.mat, r=0, name="foil")
    return done()


def piezo(on):
    """The disc under the bridge: brass, with its white crystal and two wires."""
    disc = lathe([(0, 0), (54, 0), (54, 3, 0.8), (0, 3)], mats.brushed("disc", (0.76, 0.48, 0.18), 0.28, 0.6, "spun"), "Y", 200, "disc")
    crystal = lathe([(0, 3), (36, 3), (36, 5, 0.6), (0, 5)], mats.plain("crystal", (0.62, 0.62, 0.60), 0.5), "Y", 160, "crystal")
    for part in (disc, crystal):
        part.location = (0, 0.14, MID / 100)
    from aw.geo import wire
    for sign, tone in ((1, (0.30, 0.012, 0.010)), (-1, (0.014, 0.014, 0.015))):
        path = [(22 + 10 * t * 11, 7 + 4 * math.sin(3 * t), MID + sign * (6 + 5 * math.sin(math.pi * t)) - 8 * t) for t in np.linspace(0, 1, 40)]
        wire(path, 2.1, mats.plain(f"wire{sign}", tone, 0.45), "lead")
    for sign in (1, -1):
        solder = lathe([(5, 0), (4.4, 2.5, 1), (0, 4)], steel(), "Y", 32, "solder")
        solder.location = (0.22, 0.09, (MID + sign * 6) / 100)
    return done()


OBJECTS = {f"pickup/{key}": build for key, build in {
    "single-coil": single_coil, "single-coil-hot": single_coil_hot, "single-coil-stacked": single_coil_stacked,
    "p90": p90, "humbucker": humbucker, "humbucker-hot": humbucker_hot, "humbucker-active": humbucker_active,
    "humbucker-mini": humbucker_mini, "split-coil": split_coil, "filtertron": filtertron, "lipstick": lipstick,
    "gold-foil": gold_foil, "piezo": piezo}.items()}
