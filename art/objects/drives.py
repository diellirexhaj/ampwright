"""Drive pedals. Every one has its own silhouette, material and arrangement of the same three knobs."""
import numpy as np

from aw import mats, parts
from aw.geo import arc, box, cut, lathe, pebble, plate, prism, wire

NAMES = {"drive": "Drive", "tone": "Tone", "level": "Level"}


def rubber(w, depth, z=12, x=0):
    box(x - w / 2 + 12, x + w / 2 - 12, 12, depth - 12, 0, z, mats.plain("rubber", (0.012, 0.012, 0.012), 0.8), r=1)


def knobs(places, style, ink, y=0, names=NAMES, size=20):
    """`places` maps a knob id to (x, z, size letter[, side the name stands on])."""
    controls = []
    for key, (x, z, letter, *side) in places.items():
        sprite = f"knob/{style}-{letter}"
        r = parts.KNOBS[sprite][1] / 2
        controls.append((key, "knob", sprite, x, y, z))
        if side and side[0] == "right":
            parts.label(names[key], x + r + 16, z - 7, y, size, ink, "LEFT")
        elif side and side[0] == "left":
            parts.label(names[key], x - r - 16, z - 7, y, size, ink, "RIGHT")
        else:
            parts.label(names[key], x, z - r - 27, y, size, ink)
    return controls


def stand(x, z, lamp, y=0, sunk=0):
    """Footswitch and pilot lamp."""
    return [("power", "power", "power/foot", x, y + sunk, z), ("lamp", "lamp", "lamp/jewel", lamp[0], y, lamp[1])]


def name(words, z, ink, y=0, x=0, size=18, align="CENTER"):
    parts.label(words, x, z, y, size, ink, align)


def green_overdrive(on):
    """The idea: a block of glazed stoneware with a hollow for the foot."""
    w, height, depth, foot = 300, 486, 140, 6
    cx, cz, flat, rim = 0, 116, 36, 70

    def hollow(x, z):
        r = np.hypot(x - cx, z - cz)
        return 15 * (0.5 + 0.5 * np.cos(np.pi * np.clip((r - flat) / (rim - flat), 0, 1)))

    rubber(w, depth)
    pebble(-w / 2, w / 2, 0, depth, foot, height, 13,
           mats.glaze("green", (0.004, 0.058, 0.038), (0.010, 0.120, 0.074), (0.26, 0.40, 0.29)), hollow, step=2.5)
    controls = knobs({"drive": (0, 384, "l"), "tone": (-84, 262, "s"), "level": (84, 262, "s")}, "ebony", "ivory")
    name("Green overdrive", 23, "ivory")
    return {"body": (w, height, depth), "controls": controls + stand(cx, cz, (0, 252), 0, 15)}


def hard_distortion(on):
    """The idea: a slab of weathering steel, sawn through from top to bottom, one half set back."""
    w, height, depth = 300, 470, 140
    rubber(w, depth)
    rust = mats.corten()
    box(-w / 2, 8, 0, depth, 6, height, rust, r=1.6, name="left")
    box(13, w / 2, 16, depth, 6, height - 44, rust, r=1.6, name="right")
    controls = knobs({"drive": (-71, 400, "m"), "tone": (-71, 262, "m"), "level": (-71, 124, "m")}, "steel", "ivory")
    return {"body": (w, height, depth), "controls": controls + stand(82, 92, (82, 372), 16)}


def clean_boost(on):
    """The idea: nothing but the block. Bead-blasted aluminium, three small knobs, one fine groove."""
    w, height, depth = 280, 440, 130
    rubber(w, depth)
    s = mats.Shader("blasted", (0.70, 0.705, 0.71), 0.40, 1.0)
    s.set("Normal", s.bump(s.noise(s.coords(), 60, 2, 0.6), 0.25, 0.5))
    block = prism(plate(-w / 2, w / 2, 6, height, 5), 0, depth, s.mat, r=2.2, name="block")
    cut(block, box(-w / 2 - 9, w / 2 + 9, -9, 5, 268, 271.5, s.mat, r=0, name="groove"))
    controls = knobs({"drive": (-87, 366, "s"), "tone": (0, 366, "s"), "level": (87, 366, "s")}, "ebony", "black")
    name("Clean boost", 28, "black", x=0)
    return {"body": (w, height, depth), "controls": controls + stand(0, 118, (0, 222))}


def round_fuzz(on):
    """The idea: an arch. Ochre glaze, one big knob at its centre, the small ones beside the foot."""
    w, height, depth = 310, 470, 140
    r = w / 2
    rubber(w, depth)
    outline = [(-r, 6), (r, 6), *arc(0, height - r, r, 0, 180, 72)]
    prism(outline, 0, depth, mats.glaze("ochre", (0.50, 0.200, 0.016), (0.80, 0.390, 0.045), (0.86, 0.64, 0.32)), r=12,
          segments=8, name="arch")
    controls = knobs({"drive": (0, height - r, "l"), "tone": (-93, 164, "s"), "level": (93, 164, "s")}, "ivory", "black")
    name("Round fuzz", 28, "black")
    return {"body": (w, height, depth), "controls": controls + stand(0, 104, (0, 190)), "shadows": 0.45}


def treble_boost(on):
    """The idea: a tower. Brushed copper, slim and tall, everything on one line."""
    w, height, depth = 208, 520, 140
    rubber(w, depth)
    copper = mats.brushed("copper", (0.80, 0.320, 0.155), 0.26, 0.7)
    box(-w / 2, w / 2, 0, depth, 6, height, copper, r=2.0, name="tower")
    controls = knobs({"drive": (0, 456, "s"), "tone": (0, 350, "s"), "level": (0, 244, "s")}, "ebony", "black")
    name("Treble boost", 26, "black")
    return {"body": (w, height, depth), "controls": controls + stand(0, 104, (-70, 180)), "shadows": 0.6}


def big_fuzz(on):
    """The idea: a cushion. Wide and low, violet felt, three knobs too big for it."""
    w, height, depth = 320, 390, 150
    rubber(w - 30, depth)
    pebble(-w / 2, w / 2, 0, depth, 6, height, 34, mats.felt("violet", (0.120, 0.040, 0.210)), step=5, segments=14)
    controls = knobs({"drive": (-104, 300, "m"), "tone": (0, 300, "m"), "level": (104, 300, "m")}, "fin", "ivory")
    name("Big fuzz", 24, "ivory")
    return {"body": (w, height, depth), "controls": controls + stand(0, 112, (0, 196))}


def transparent_overdrive(on):
    """The idea: a solid block of clear resin. The circuit hangs inside like an insect in amber."""
    w, height, depth = 300, 470, 120
    rubber(w, depth, 6)
    resin = mats.cast("aqua", (0.62, 0.90, 0.88), 420)
    block = prism(plate(-w / 2, w / 2, 6, height, 10), 0, depth, resin, r=4, segments=6, name="block")
    block.visible_shadow = False                # light reaches the inside, without the noise of caustics
    board = mats.plain("board", (0.80, 0.80, 0.78), 0.6)
    box(-w / 2 + 9, w / 2 - 9, 62, 65, 16, height - 10, board, r=1, name="board")
    copper = mats.metal("trace", (0.78, 0.42, 0.20), 0.25)
    for k in range(8):                          # eight lines come down to the middle knob, four from each side
        wire([(-31.5 + 9 * k, 61.6, height - 44), (-31.5 + 9 * k, 61.6, 268)], 1.5, copper, "trace")
    black = mats.plain("chip", (0.012, 0.012, 0.013), 0.4)
    silver = mats.metal("steel", (0.62, 0.62, 0.63), 0.17)
    for side in (-1, 1):
        x, z = side * 92, 256
        box(x - 17, x + 17, 50, 61, z - 26, z + 26, black, r=1.4, name="chip")
        for k in range(4):
            zz = z - 18 + 13 * k
            wire([(x, 61.6, zz), (0, 61.6, zz)], 1.5, copper, "trace")
            for sx in (-1, 1):
                box(x + sx * 19 - 3, x + sx * 19 + 3, 55, 61.5, zz - 2, zz + 2, silver, r=0.4, name="leg")
    tones = [(0.42, 0.060, 0.030), (0.55, 0.36, 0.05), (0.020, 0.10, 0.25), (0.42, 0.060, 0.030)]
    for x, tone in zip((-112, -80, 80, 112), tones):
        can = lathe([(0, 0), (11, 0), (11, 38, 2.4), (0, 38)], mats.plain(f"can{tone[0]}", tone, 0.35), "Z", 48, "can")
        can.location = (x / 100, 0.48, 92 / 100)
    controls = knobs({"drive": (-78, 384, "m"), "tone": (78, 384, "m"), "level": (0, 262, "m")}, "steel", "black")
    name("Transparent overdrive", 42, "black")
    # Clear resin shows no shadow on its surface, and the ones on the board would lie behind the labels.
    return {"body": (w, height, depth), "controls": controls + stand(0, 126, (92, 184)), "shadows": False}


def octave_fuzz(on):
    """The idea: two to one. A block carries its half, both in the same matt ultramarine."""
    w, height, depth = 300, 486, 150
    rubber(w, depth)
    pigment = mats.plain("ultramarine", (0.010, 0.030, 0.42), 0.92, 0.12)
    low = 318
    box(-w / 2, w / 2, 0, depth, 6, low, pigment, r=2.0, name="whole")
    box(0, w / 2, 26, depth, low + 0.5, height, pigment, r=2.0, name="half")
    controls = knobs({"drive": (-72, 226, "l"), "level": (78, 252, "s")}, "ivory", "ivory")
    controls += knobs({"tone": (78, 412, "s")}, "ivory", "ivory", 26)
    name("Octave fuzz", 34, "ivory", x=-72)
    foot, lamp = stand(78, 96, (-72, 90))
    return {"body": (w, height, depth), "controls": controls + [foot, lamp]}


OBJECTS = {f"drive/{key}": build for key, build in {
    "green-overdrive": green_overdrive, "hard-distortion": hard_distortion, "clean-boost": clean_boost,
    "round-fuzz": round_fuzz, "treble-boost": treble_boost, "big-fuzz": big_fuzz,
    "transparent-overdrive": transparent_overdrive, "octave-fuzz": octave_fuzz}.items()}
