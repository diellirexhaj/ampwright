"""Amplifiers. All heads are as wide as the cabinets below them, so that any pair stacks."""
import math

import numpy as np

from aw import mats, parts
from aw.geo import box, cut, frame, lathe, mesh_object, plate, prism

from .cabs import canvas

W, FOOT, DEPTH = 820, 8, 290
KNOBS = [("gain", "Gain"), ("bass", "Bass"), ("middle", "Middle"), ("treble", "Treble"),
         ("presence", "Presence"), ("master", "Master")]


def dark():
    return mats.plain("interior", (0.005, 0.0048, 0.0046), 0.7, 0.2)


def feet(w=W, depth=DEPTH):
    """A recessed base, so that the case floats on a line of shadow."""
    box(-w / 2 + 14, w / 2 - 14, 12, depth - 12, 0, FOOT + 1, dark(), r=1, name="foot")


def dials(places, y, style, ink, ticks=True, size=18):
    """Knobs with their names. `places` maps a knob id to (x, z, size letter)."""
    controls = []
    for key, name in KNOBS:
        x, z, letter = places[key]
        sprite = f"knob/{style}-{letter}"
        d = parts.KNOBS[sprite][1]
        controls.append((key, "knob", sprite, x, y, z))
        if ticks:
            parts.ticks(x, z, d, y - 0.12, ink, gap=5.5)
        parts.label(name, x, z - d / 2 - 27, y, size, ink)
    return controls


def row(x0, pitch, z, letters="ssssss"):
    return {key: (x0 + k * pitch, z, letters[k]) for k, (key, _) in enumerate(KNOBS)}


def switch(x, y, z, ink, drop=57, size=18):
    parts.label("Power", x, z - drop, y, size, ink)
    return ("power", "power", "power/bat", x, y, z)


def brit_plexi(on):
    """The idea: a vitrine. Seven valves behind one sheet of acrylic, brass below, black ash around."""
    height, t, panel = 336, 20, 122
    z0, z1 = FOOT, height
    feet()
    frame(W, z0, z1, DEPTH, t, mats.ash("black"), r=1.6)
    inner = W / 2 - t
    bottom, top = z0 + t, z1 - t
    shelf = bottom + panel
    box(-inner, inner, DEPTH - 12, DEPTH - 4, bottom, top, dark(), r=0, name="back")
    # Brass front plate, and the shelf the valves stand on.
    brass = mats.brushed("brass", mats.BRASS, 0.24, 0.75)
    box(-inner + 1, inner - 1, 22, 26, bottom + 1, shelf, brass, r=1.0, name="panel")
    box(-inner + 1, inner - 1, 26.5, DEPTH - 12, shelf - 6, shelf - 1.5,
        mats.powder("shelf", (0.020, 0.019, 0.018), 0.45), r=0.5, name="shelf")
    for x in (-318, -254, -190):
        parts.valve(x, 112, shelf - 1.5, 15.5, 90, on, f"small{x}")
    for x in (-38, 74, 186, 298):
        parts.valve(x, 124, shelf - 1.5, 23, 134, on, f"power{x}")
    # One sheet over everything, set back from the frame with a gap all round.
    box(-inner + 1.5, inner - 1.5, 7, 15, bottom + 1.5, top - 1.5, mats.clear("acrylic", (0.97, 0.975, 0.97), 0.36),
        r=0.8, name="acrylic")
    controls = dials(row(-322, 110, bottom + 77), 7, "ebony", "black")
    controls.append(switch(334, 7, bottom + 77, "black"))
    return {"body": (W, height, DEPTH), "controls": controls, "lit": (-inner + 2, inner - 2, shelf - 14, top - 2)}


def brit_800(on):
    """The idea: a stack of shelves. Black steel blades, one above the other, with the valves' light behind."""
    height, t, panel = 336, 11, 128
    steel = mats.powder("black", (0.013, 0.013, 0.014), 0.42)
    feet()
    frame(W, FOOT, height, DEPTH, t, steel, r=2.2)
    inner, bottom, top = W / 2 - t, FOOT + t, height - t
    shelf = bottom + panel
    box(-inner, inner, 8, 22, bottom, shelf, steel, r=1.4, name="panel")
    count = 8
    pitch = (top - shelf) / count
    for k in range(count):
        z = shelf + pitch * (k + 0.5)
        box(-inner + 0.5, inner - 0.5, 6, 74, z - 2.2, z + 2.2, steel, r=0.9, name="blade")
    box(-inner, inner, 190, 194, shelf, top, dark(), r=0, name="back")
    for k in range(6):
        parts.valve(-300 + 120 * k, 128, shelf - 1, 27, top - shelf - 12, on, f"power{k}")
    box(-inner, inner, 74, 190, shelf - 4, shelf, dark(), r=0, name="floor")
    controls = dials(row(-322, 110, bottom + 80), 8, "brass", "ivory")
    controls.append(switch(334, 8, bottom + 80, "ivory"))
    return {"body": (W, height, DEPTH), "controls": controls, "lit": (-inner + 1, inner - 1, shelf + 1, top - 1)}


def us_clean(on):
    """The idea: a drawing in silver. Pale linen in an aluminium frame, one long line pressed into it."""
    height, t, strip = 336, 9, 124
    feet()
    bright = mats.brushed("frame", (0.66, 0.665, 0.67), 0.26, 0.6)
    frame(W, FOOT, height, DEPTH, t, bright, r=1.4)
    inner, bottom, top = W / 2 - t, FOOT + t, height - t
    edge = top - strip
    box(-inner + 1, inner - 1, 6, 20, edge, top - 1, mats.brushed("black-sheet", (0.050, 0.050, 0.054), 0.34, 0.6),
        r=1.0, name="panel")
    box(-inner, inner, 30, 34, bottom, edge, dark(), r=0, name="back")
    linen = mats.cloth("linen", 2 * inner - 3, edge - bottom - 3, 3, ((0.30, 0.31, 0.32), (0.56, 0.57, 0.58)),
                       ((0.24, 0.26, 0.28), (0.62, 0.62, 0.61)), 5)
    half, mid, r = 300, (bottom + edge) / 2, 26

    def lozenge(x, z):
        return np.hypot(np.maximum(np.abs(x) - half, 0), z - mid) - r
    canvas(-inner + 1.5, inner - 1.5, bottom + 1.5, edge - 1.5, 16, linen, shape=lozenge, push=9)
    z = edge + 78
    controls = dials(row(-268, 100, z), 6, "steel", "ivory")
    controls.append(("lamp", "lamp", "lamp/jewel", -358, 6, z))
    controls.append(switch(346, 6, z, "ivory"))
    return {"body": (W, height, DEPTH), "controls": controls}


def us_high_gain(on):
    """The idea: a forge. Fins of dark steel under cut corners, heat low down between them."""
    height, panel, corner = 360, 146, 46
    x0, x1, z0, z1 = -W / 2, W / 2, FOOT, height
    feet()
    gun = mats.brushed("gunmetal", (0.115, 0.118, 0.125), 0.34, 0.5)
    outline = [(x0, z0), (x1, z0), (x1, z1 - corner), (x1 - corner, z1), (x0 + corner, z1), (x0, z1 - corner)]
    body = prism(outline, 0, DEPTH, gun, r=2.0, name="body")
    t, low = 15, z0 + panel
    c = corner - t * 0.41
    inner = [(x0 + t, low), (x1 - t, low), (x1 - t, z1 - t - c), (x1 - t - c, z1 - t), (x0 + t + c, z1 - t), (x0 + t, z1 - t - c)]
    cut(body, prism(inner, -20, 86, gun, r=0, name="opening"))
    s = mats.Shader(f"heat-{on}", (0.006, 0.006, 0.0065), 0.7)
    if on:
        z = s.node("ShaderNodeSeparateXYZ", {0: s.node("ShaderNodeTexCoord").outputs["Object"]}).outputs["Z"]
        s.set("Emission Color", (1.0, 0.20, 0.0, 1))
        s.set("Emission Strength", s.math("MULTIPLY", s.math("POWER", s.span(z, 0, 0.95, 1, 0), 3.0), 0.62))
    wall = prism([(x, z - low) for x, z in inner], 80, 84, s.mat, r=0, name="heat")
    wall.location.z = low / 100
    n = 35
    for k in range(n):
        x = (x1 - t) * 2 * ((k + 0.5) / n - 0.5)
        roof = z1 - t - max(0, abs(x) + 3 - (x1 - t - c))
        box(x - 2.6, x + 2.6, 5, 80, low - 1, roof + 1, gun, r=1.0, segments=3, name="fin")
    places = row(-316, 107, z0 + 88, "mmmmmm")
    controls = dials(places, 0, "steel", "ivory")
    controls.append(switch(338, 0, z0 + 88, "ivory", 68))
    return {"body": (W, height, DEPTH), "controls": controls, "lit": (x0 + t, x1 - t, low, z1 - t)}


def us_lead(on):
    """The idea: a grand piano. Aubergine lacquer, round corners, one long slot for the sound."""
    height, r = 336, 44
    feet(W - 40)
    skin = mats.lacquer("aubergine", (0.036, 0.0062, 0.020))
    body = prism(plate(-W / 2, W / 2, FOOT, height, r), 0, DEPTH, skin, r=9, segments=8, name="body")
    z, h = 262, 27
    slot = prism(plate(-338, 338, z - h, z + h, h - 0.1), -30, 46, skin, r=0, name="slot")
    cut(body, slot)
    gold = mats.metal("gold-rod", (0.76, 0.48, 0.18), 0.2)
    for k in range(-34, 35):                    # brass strings across the opening
        x = k * 9.6
        half = math.sqrt(max(0, h ** 2 - max(0, abs(x) - (338 - h)) ** 2))
        if half > 4:
            rod = lathe([(0, 0), (1.5, 0), (1.5, 2 * half), (0, 2 * half)], gold, "Z", 24, "string")
            rod.location = (x / 100, 0.22, (z - half) / 100)
    box(-340, 340, 45, 47, z - h - 2, z + h + 2, dark(), r=0, name="back")
    places = {"gain": (-306, 134, "l"), "bass": (-160, 118, "s"), "middle": (-62, 118, "s"), "treble": (36, 118, "s"),
              "presence": (134, 118, "s"), "master": (266, 134, "l")}
    controls = dials(places, 0, "brass", "ivory")
    controls.append(("lamp", "lamp", "lamp/jewel", 362, 0, 178))
    controls.append(switch(362, 0, 102, "ivory"))
    return {"body": (W, height, DEPTH), "controls": controls}


def solid_state_clean(on):
    """The idea: a radiator by an engineer. White steel, one field of holes, controls in a square."""
    height = 336
    feet()
    white = mats.powder("white", (0.66, 0.67, 0.675), 0.45)
    x0, x1, z0, z1 = -W / 2, W / 2, FOOT, height
    body = prism(plate(x0, x1, z0, z1, 16), 0, DEPTH, white, r=2.5, name="body")
    a, b, low, high = x0 + 26, 82, z0 + 26, z1 - 26
    cut(body, prism(plate(a, b, low, high, 6), -20, 40, white, r=0, name="opening"))
    sheet = mats.perforated("white", (0.60, 0.61, 0.615), 13, 7.6, 0.45, 0.0)
    box(a, b, 9, 11, low, high, sheet, r=0, name="sheet")
    box(a, b, 38, 40, low, high, dark(), r=0, name="back")
    xs, places = (142, 238, 334), {}
    for k, (key, _) in enumerate(KNOBS):
        places[key] = (xs[k % 3], (270, 162)[k // 3], "s")
    controls = dials(places, 0, "ebony", "black")
    controls.append(("lamp", "lamp", "lamp/jewel", 238, 0, 66))
    controls.append(("power", "power", "power/bat", 334, 0, 62))
    parts.label("Power", 134, 60, 0, 18, "black")
    return {"body": (W, height, DEPTH), "controls": controls}


def us_tweed(on):
    """The idea: a picnic basket turned furniture. Pale ash, straw-coloured cloth, resin knobs."""
    height, t, strip = 352, 24, 122
    feet()
    frame(W, FOOT, height, DEPTH, t, mats.ash("pale"), r=5)
    inner, bottom, top = W / 2 - t, FOOT + t, height - t
    edge = top - strip
    leather = mats.lacquer("chestnut", (0.050, 0.016, 0.0065), 0.38, 0.4)
    box(-inner + 1, inner - 1, 8, 24, edge, top - 1, leather, r=2.0, name="panel")
    box(-inner, inner, 34, 38, bottom, edge, dark(), r=0, name="back")
    straw = mats.cloth("straw", 2 * inner - 3, edge - bottom - 3, 4, ((0.30, 0.17, 0.062), (0.56, 0.39, 0.18)),
                       ((0.22, 0.11, 0.040), (0.62, 0.45, 0.24)), 8)
    canvas(-inner + 1.5, inner - 1.5, bottom + 1.5, edge - 1.5, 20, straw)
    for x in (-inner / 3, inner / 3):           # two posts divide the cloth in three
        box(x - 7, x + 7, 6, 34, bottom - 1, edge + 1, mats.ash("pale"), r=2.5, name="post")
    z = edge + 77
    controls = dials(row(-268, 100, z), 8, "ivory", "ivory")
    controls.append(("lamp", "lamp", "lamp/jewel", -346, 8, z))
    controls.append(switch(336, 8, z, "ivory"))
    return {"body": (W, height, DEPTH), "controls": controls}


def brit_chime(on):
    """The idea: a chime. Brass tubes of rising length hang in a walnut case."""
    height, t, panel = 372, 20, 122
    feet()
    frame(W, FOOT, height, DEPTH, t, mats.ash("walnut"), r=2.4)
    inner, bottom, top = W / 2 - t, FOOT + t, height - t
    shelf = bottom + panel
    box(-inner, inner, 120, 124, shelf, top, dark(), r=0, name="back")
    box(-inner, inner, 26, 120, shelf - 6, shelf - 1, mats.ash("walnut"), r=0.5, name="shelf")
    box(-inner + 1, inner - 1, 8, 26, bottom + 1, shelf, mats.powder("midnight", (0.010, 0.017, 0.030), 0.4), r=1.4, name="panel")
    gold = mats.brushed("tube", (0.74, 0.46, 0.17), 0.30, 0.5)
    n = 29
    pitch = 2 * inner / n
    for k in range(n):
        x = (k + 0.5 - n / 2) * pitch
        gap = 16 + 78 * (0.5 - 0.5 * math.cos(2 * math.pi * (k + 0.5) / n)) ** 1.2      # longest at the sides
        r = 8.6
        tube = lathe([(r - 1.6, 14), (r - 1.6, 0), (r, 0, 0.5), (r, top - shelf - gap + 4)], gold, "Z", 64, "tube")
        tube.location = (x / 100, 0.50, (shelf + gap) / 100)
        lathe([(0, 13), (r - 1.4, 13)], dark(), "Z", 24, "plug").location = tube.location
    z = bottom + 77
    controls = dials(row(-268, 100, z), 8, "ivory", "ivory")
    controls.append(("lamp", "lamp", "lamp/jewel", -346, 8, z))
    controls.append(switch(336, 8, z, "ivory"))
    return {"body": (W, height, DEPTH), "controls": controls}


def brit_loud_clean(on):
    """The idea: an instrument from an engine room. Grey plate, one big gauge, knobs like blades."""
    height, r = 336, 12
    feet()
    grey = mats.powder("battleship", (0.080, 0.097, 0.105), 0.46)
    prism(plate(-W / 2, W / 2, FOOT, height, r), 0, DEPTH, grey, r=3, name="body")
    gx, gz, gr = -300, 172, 83
    s = mats.Shader(f"dial-{on}", (0.62, 0.585, 0.50), 0.6)
    if on:
        s.set("Emission Color", (1.0, 0.62, 0.26, 1))
        s.set("Emission Strength", 0.36)
    face = lathe([(gr, 0), (0, 0.1)], s.mat, "Y", 96, "dial")
    face.location = (gx / 100, -0.004, gz / 100)
    ring = lathe([(gr - 5, 0), (gr - 5, 11, 1.5), (gr + 3, 14, 2.5), (gr + 9, 0)], mats.metal("steel", (0.62, 0.62, 0.63), 0.17),
                 "Y", 200, "ring")
    ring.location = (gx / 100, 0, gz / 100)
    ink = mats.ink("black")
    verts, faces = [], []
    for k in range(21):                         # a plain scale, five long marks
        a = math.radians(-60 + 6 * k)
        s_, c_ = math.sin(a), math.cos(a)
        r1 = gr - 16
        r0, w = r1 - (13 if k % 5 == 0 else 7), 1.1 if k % 5 == 0 else 0.7
        at = len(verts)
        for rr, side in ((r0, -1), (r0, 1), (r1, 1), (r1, -1)):
            verts.append((gx + s_ * rr + c_ * side * w, -0.8, gz - 22 + c_ * rr - s_ * side * w))
        faces.append((at, at + 1, at + 2, at + 3))
    mesh_object("scale", verts, faces, ink, smooth=False)
    a = math.radians(-34)
    s_, c_ = math.sin(a), math.cos(a)
    base = (gx, gz - 22)
    needle = [(base[0] - c_ * 1.2, base[1] + s_ * 1.2), (base[0] + c_ * 1.2, base[1] - s_ * 1.2), (base[0] + s_ * 57, base[1] + c_ * 57)]
    prism(needle, -6, -5, ink, r=0, name="needle")
    hub = lathe([(9, 0), (9, 7, 1), (0, 8)], mats.plain("bakelite", (0.010, 0.009, 0.009), 0.35), "Y", 48, "hub")
    hub.location = (base[0] / 100, 0, base[1] / 100)
    controls = dials(row(-142, 84, 172), 0, "fin", "ivory")
    controls.append(switch(362, 0, 172, "ivory"))
    return {"body": (W, height, DEPTH), "controls": controls, "lit": (gx - gr, gx + gr, gz - gr, gz + gr)}


def direct(on):
    """The idea: no loudspeaker, no furniture. One slab of white stoneware for the desk."""
    from aw.geo import pebble
    w, height, depth = 670, 190, 200
    box(-w / 2 + 16, w / 2 - 16, 14, depth - 14, 0, 12, mats.plain("rubber", (0.012, 0.012, 0.012), 0.8), r=1)
    pebble(-w / 2, w / 2, 0, depth, 6, height, 16,
           mats.glaze("white", (0.42, 0.42, 0.40), (0.60, 0.60, 0.575), (0.30, 0.26, 0.21)), step=4)
    controls = dials(row(-264, 88, 112), 0, "ebony", "black")
    controls.append(("lamp", "lamp", "lamp/jewel", 272, 0, 162))
    controls.append(switch(272, 0, 96, "black", 41))
    return {"body": (w, height, depth), "controls": controls}


OBJECTS = {f"amp/{key}": build for key, build in {
    "brit-plexi": brit_plexi, "brit-800": brit_800, "us-clean": us_clean, "us-high-gain": us_high_gain,
    "us-lead": us_lead, "solid-state-clean": solid_state_clean, "us-tweed": us_tweed, "brit-chime": brit_chime,
    "brit-loud-clean": brit_loud_clean, "direct": direct}.items()}
