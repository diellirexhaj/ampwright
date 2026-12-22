"""Everything that is neither an amplifier, a cabinet nor a drive: dynamics, filters, modulation,
delay, reverb and the tuner.

The modulation pedals are one series: the same upright block, and the movement each effect makes
carved into its front as a relief. Colour, relief and the arrangement of the knobs tell them apart."""
import math

import numpy as np

from aw import mats, parts
from aw.geo import box, cut, group, lathe, mesh_object, pebble, plate, prism, wire

from .drives import knobs, name, rubber, stand

W, H, D = 300, 486, 140
FOOT_Z = 116


def smooth(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def field(z0=48, z1=244, soft=8, keep=43, inset=20, cz=FOOT_Z):
    """Where a relief is carved: a band across the front, without a flat round place for the foot."""
    def mask(x, z):
        side = smooth((W / 2 - inset - np.abs(x)) / soft)
        return side * smooth((z - z0) / soft) * smooth((z1 - z) / soft) * smooth((np.hypot(x, z - cz) - keep) / 10)
    return mask


# --- modulation -------------------------------------------------------------------------------------------------

def ripples(x, z):
    """Chorus: two sources of the same wave, a little apart."""
    a, b = np.hypot(x + 66, z - FOOT_Z), np.hypot(x - 66, z - FOOT_Z)
    return 3.4 * (1 + (np.cos(a / 3.6) + np.cos(b / 3.6)) / 2)


def comb(x, z):
    """Flanger: the teeth of a comb filter, close below and far apart above, bent by the sweep."""
    t = (z - 20 + 34 * np.sin((x + 150) / 300 * math.pi)) / 250
    return 5.0 * (0.5 + 0.5 * np.cos(2 * math.pi * 11 * np.clip(t, 0.02, 2) ** 0.55))


def rings(x, z):
    """Phaser: circles in step around the foot."""
    r = np.hypot(x, z - FOOT_Z)
    return 6.0 * smooth(0.5 + 1.1 * np.cos(2 * math.pi * r / 21))


def pulse(x, z):
    """Vibe: one heavy throb, rising fast and falling slowly."""
    r = np.hypot(x, z - FOOT_Z)
    t = np.clip((r - 46) / 84, 0, 1)
    return 15 * np.where(t < 0.3, smooth(t / 0.3), smooth((1 - t) / 0.7))


def bars(x, z):
    """Tremolo: on, off, on, off."""
    return 7.0 * smooth(0.5 + 2.6 * np.cos(2 * math.pi * (x + 22) / 44))


def snakes(x, z):
    """Vibrato: straight lines that waver."""
    return 5.0 * (0.5 + 0.5 * np.cos(2 * math.pi * (z + 9 * np.sin(x / 15.5)) / 19))


def spiral(x, z):
    """Rotary speaker: arms that turn."""
    r, a = np.hypot(x, z - FOOT_Z), np.arctan2(z - FOOT_Z, x)
    return 7.0 * smooth(0.5 + 0.9 * np.cos(3 * a - r / 7.5))


MOD_NAMES = {"rate_hz": "Rate", "depth": "Depth", "mix": "Mix"}
IN_A_ROW = {"rate_hz": (-92, 404, "s"), "depth": (0, 404, "s"), "mix": (92, 404, "s")}
STEPS = {"rate_hz": (-88, 424, "s"), "depth": (0, 384, "s"), "mix": (88, 344, "s")}
PEAK = {"rate_hz": (0, 418, "m"), "depth": (-92, 334, "s"), "mix": (92, 334, "s")}
VALLEY = {"rate_hz": (-84, 420, "s"), "depth": (84, 420, "s"), "mix": (0, 330, "s")}
SOLO = {"rate_hz": (-66, 376, "l"), "depth": (86, 420, "s"), "mix": (86, 318, "s")}
LOW = {"rate_hz": (-86, 384, "m"), "depth": (22, 384, "s"), "mix": (100, 384, "s")}


def modulation(relief, title, material, layout, style, ink, lamp, shadows=True):
    def build(on):
        rubber(W, D)
        where = field()
        pebble(-W / 2, W / 2, 0, D, 6, H, 6, material(), lambda x, z: relief(x, z) * where(x, z), step=1.6, segments=6, name="body")
        controls = knobs(layout, style, ink, names=MOD_NAMES)
        name(title, 26, ink)
        return {"body": (W, H, D), "controls": controls + stand(0, FOOT_Z, lamp), "shadows": shadows}
    return build


chorus = modulation(ripples, "Chorus", lambda: mats.lacquer("ice", (0.250, 0.440, 0.560), 0.4, 0.35), IN_A_ROW, "steel", "black", (0, 290))
flanger = modulation(comb, "Flanger", lambda: mats.lacquer("petrol", (0.008, 0.085, 0.105), 0.4, 0.35), STEPS, "ivory", "ivory", (-88, 300))
phaser = modulation(rings, "Phaser", lambda: mats.lacquer("lilac", (0.375, 0.275, 0.580), 0.4, 0.35), PEAK, "ebony", "black", (0, 268), 0.5)
vibe = modulation(pulse, "Vibe", lambda: mats.lacquer("oxblood", (0.135, 0.012, 0.010), 0.4, 0.35), SOLO, "ivory", "ivory", (0, 268))
tremolo = modulation(bars, "Tremolo", lambda: mats.lacquer("sage", (0.250, 0.345, 0.220), 0.4, 0.35), LOW, "brass", "black", (61, 290), 0.5)
vibrato = modulation(snakes, "Vibrato", lambda: mats.lacquer("coral", (0.690, 0.210, 0.138), 0.4, 0.35), VALLEY, "ivory", "black", (110, 290), 0.5)
rotary = modulation(spiral, "Rotary", lambda: mats.ash("walnut"), IN_A_ROW, "brass", "ivory", (0, 290))


# --- delay ------------------------------------------------------------------------------------------------------

DELAY_NAMES = {"time_ms": "Time", "feedback": "Feedback", "mix": "Mix"}


def tape(on):
    """The idea: the loop itself. Two reels and a band of tape under a sheet of acrylic."""
    rubber(W, D)
    cream = mats.lacquer("cream", (0.560, 0.500, 0.380), 0.4, 0.35)
    body = prism(plate(-W / 2, W / 2, 6, H, 18), 0, D, cream, r=3, name="body")
    x0, x1, z0, z1 = -128, 128, 326, 464
    cut(body, prism(plate(x0, x1, z0, z1, 8), -20, 34, cream, r=0, name="opening"))
    box(x0, x1, 33, 36, z0, z1, mats.plain("interior", (0.012, 0.011, 0.010), 0.6, 0.3), r=0, name="back")
    gold, band = mats.metal("steel", (0.62, 0.62, 0.63), 0.17), mats.Shader("tape", (0.085, 0.032, 0.014), 0.25).mat
    cz, reels = (z0 + z1) / 2 + 6, ((-66, 45), (66, 34))
    for x, r in reels:
        pack = lathe([(15, -8), (r, -8, 1), (r, 6, 1), (15, 6)], band, "Y", 160, "pack")
        hub = lathe([(0, 0), (4, 0), (4, 10, 1), (16, 9, 1), (16, -8)], gold, "Y", 96, "hub")
        for part in (pack, hub):
            part.location = (x / 100, 0.20, cz / 100)
        for k in range(3):                      # three round windows in the hub
            a = math.radians(90 + 120 * k)
            hole = lathe([(3.2, 0), (0, 0.1)], mats.plain("void", (0.004, 0.004, 0.004), 0.9), "Y", 32, "window")
            hole.location = ((x + 10 * math.cos(a)) / 100, 0.100, (cz + 10 * math.sin(a)) / 100)
    low = z0 + 13
    for x in (-112, -40, 40, 112):              # guide posts along the bottom
        lathe([(0, 0), (5, 0), (5, 16, 1), (0, 16)], gold, "Y", 48, "post").location = (x / 100, 0.30, low / 100)
    path = [(-111, cz), (-116, low - 2), (-112, low - 6), (112, low - 6), (116, low - 2), (100, cz)]
    for (xa, za), (xb, zb) in zip(path, path[1:]):
        dx, dz = xb - xa, zb - za
        n = math.hypot(dx, dz)
        ox, oz = -dz / n * 0.7, dx / n * 0.7
        mesh_object("band", [(xa - ox, 16, za - oz), (xb - ox, 16, zb - oz), (xb - ox, 28, zb - oz), (xa - ox, 28, za - oz),
                             (xa + ox, 16, za + oz), (xb + ox, 16, zb + oz), (xb + ox, 28, zb + oz), (xa + ox, 28, za + oz)],
                    [(0, 1, 5, 4), (3, 2, 1, 0), (4, 5, 6, 7), (1, 2, 6, 5), (0, 4, 7, 3)], band, smooth=False)
    box(x0 + 1, x1 - 1, 4, 9, z0 + 1, z1 - 1, mats.clear("acrylic", (0.97, 0.975, 0.97), 0.36), r=0.6, name="acrylic")
    controls = knobs({"time_ms": (-92, 268, "s"), "feedback": (0, 268, "s"), "mix": (92, 268, "s")}, "ebony", "black", names=DELAY_NAMES)
    name("Tape delay", 28, "black")
    return {"body": (W, H, D), "controls": controls + stand(0, 104, (0, 184))}


def analog(on):
    """The idea: buckets in a row, each one a little less full than the one before."""
    rubber(W, D)
    sizes, x, spots = (38, 30, 23, 17, 12), -125, []
    for r in sizes:
        x += r
        spots.append((x, r))
        x += r + 1.5

    def dent(x, z):
        out = np.zeros_like(x)
        for k, (cx, r) in enumerate(spots):
            d = np.hypot(x - cx, z - 250)
            out = np.maximum(out, (17 - 3 * k) * np.sqrt(np.clip(1 - (d / r) ** 2, 0, 1)))
        return out

    pebble(-W / 2, W / 2, 0, D, 6, H, 12, mats.glaze("midnight", (0.006, 0.012, 0.055), (0.012, 0.030, 0.125), (0.16, 0.24, 0.40)),
           dent, step=1.6, segments=8, name="body")
    controls = knobs({"time_ms": (-78, 400, "m"), "feedback": (22, 400, "s"), "mix": (100, 400, "s")}, "ivory", "ivory", names=DELAY_NAMES)
    name("Analog delay", 28, "ivory")
    return {"body": (W, H, D), "controls": controls + stand(0, 124, (104, 124))}


def digital(on):
    """The idea: samples. A wave made of square pegs on a white field."""
    rubber(W, D)
    white = mats.powder("white", (0.66, 0.67, 0.675), 0.45)
    prism(plate(-W / 2, W / 2, 6, H, 3), 0, D, white, r=1.6, name="body")
    black = mats.plain("peg", (0.014, 0.014, 0.015), 0.45)
    n, pitch = 17, 15.6
    for k in range(n):
        x = (k - (n - 1) / 2) * pitch
        level = 5.2 * math.exp(-k / 8.5) * math.cos(k * 2 * math.pi / 5.6)
        for j in range(-5, 6):
            if (0 <= j <= round(level)) or (round(level) <= j <= 0):
                box(x - 5.6, x + 5.6, -5, 2, 250 + j * pitch - 5.6, 250 + j * pitch + 5.6, black, r=0.8, segments=2, name="peg")
    controls = knobs({"time_ms": (-92, 412, "s"), "feedback": (0, 412, "s"), "mix": (92, 412, "s")}, "ebony", "black", names=DELAY_NAMES)
    name("Digital delay", 28, "black")
    return {"body": (W, H, D), "controls": controls + stand(0, 104, (104, 104))}


# --- reverb: four rooms ------------------------------------------------------------------------------------------

REVERB_NAMES = {"decay_s": "Decay", "mix": "Mix"}


def spring(on):
    """The idea: the springs. Three of them, stretched across a black opening."""
    rubber(W, D)
    grey = mats.powder("graphite", (0.050, 0.053, 0.058), 0.5)
    body = prism(plate(-W / 2, W / 2, 6, H, 4), 0, D, grey, r=2, name="body")
    x0, x1, z0, z1 = -126, 126, 194, 326
    cut(body, box(x0, x1, -20, 46, z0, z1, grey, r=0, name="opening"))
    box(x0, x1, 45, 48, z0, z1, mats.plain("interior", (0.005, 0.0048, 0.0046), 0.7, 0.2), r=0, name="back")
    steel = mats.metal("steel", (0.62, 0.62, 0.63), 0.17)
    for k, z in enumerate((z0 + 26, (z0 + z1) / 2, z1 - 26)):
        turns, r = (30, 34, 38)[k], 11.5
        coil = []
        for i in range(turns * 18 + 1):
            a = 2 * math.pi * i / 18
            coil.append((-100 + 200 * i / (turns * 18), 22 - r * math.cos(a), z + r * math.sin(a)))
        wire([(-127, 22, z), (-104, 22, z), *coil, (104, 22, z), (127, 22, z)], 1.25, steel, "spring", resolution=3)
    controls = knobs({"decay_s": (-70, 412, "m"), "mix": (70, 412, "m")}, "steel", "ivory", names=REVERB_NAMES)
    name("Spring reverb", 26, "ivory")
    return {"body": (W, H, D), "controls": controls + stand(0, 112, (104, 112))}


def sheet(on):
    """The idea: the plate. A bare sheet of steel hangs in front of the block by four pins."""
    rubber(W, D)
    prism(plate(-W / 2, W / 2, 6, H, 4), 0, D, mats.powder("fog", (0.330, 0.365, 0.385), 0.5), r=2, name="body")
    steel = mats.brushed("sheet", (0.66, 0.665, 0.67), 0.22, 0.75)
    box(-122, 122, -15, -12, 168, 464, steel, r=0.7, name="sheet")
    pin = mats.metal("steel", (0.62, 0.62, 0.63), 0.17)
    for x in (-108, 108):
        for z in (182, 450):
            lathe([(0, 0), (4.6, 0), (4.6, 17.5, 1), (0, 18)], pin, "Y", 48, "pin").location = (x / 100, 0, z / 100)
    controls = knobs({"decay_s": (0, 390, "l"), "mix": (0, 248, "s")}, "ebony", "black", -15, REVERB_NAMES)
    name("Plate reverb", 26, "black")
    return {"body": (W, H, D), "controls": controls + stand(0, 104, (104, 104))}


def nested(shape, count, step, depth):
    """Steps that lead inwards: how deep each point lies when `shape` is its distance to the outline."""
    def dent(x, z):
        out = np.zeros_like(x)
        inside = -shape(x, z)
        for k in range(count):
            out += depth * smooth(inside / 1.6 - k * step / 1.6)
        return out
    return dent


def room(on):
    """The idea: a room seen from outside. Square steps lead into the concrete."""
    rubber(W, D)

    def outline(x, z):
        return np.maximum(np.abs(x) - 116, np.abs(z - 266) - 74)

    pebble(-W / 2, W / 2, 0, D, 6, H, 3, mats.stone("concrete", (0.300, 0.296, 0.287), (0.205, 0.202, 0.197)),
           nested(outline, 5, 13, 11), step=1.2, segments=4, name="body")
    controls = knobs({"decay_s": (-70, 412, "s"), "mix": (70, 412, "s")}, "ebony", "black", names=REVERB_NAMES)
    name("Room reverb", 26, "black")
    return {"body": (W, H, D), "controls": controls + stand(0, 112, (104, 112)), "shadows": 0.45}


def hall(on):
    """The idea: a nave. Arches of white plaster, one behind the other."""
    rubber(W, D)
    r, base, spring_line = 104, 178, 252

    def outline(x, z):
        arch = np.hypot(x, np.maximum(z - spring_line, 0)) - r
        return np.maximum(np.where(z > spring_line, arch, np.abs(x) - r), base - z)

    def dent(x, z):                              # the floor stays level, only the arches step back
        out, inside = np.zeros_like(x), -outline(x, z)
        side = np.where(z > spring_line, r - np.hypot(x, z - spring_line), r - np.abs(x))
        for k in range(6):
            out += 10 * smooth(side / 1.6 - k * 12 / 1.6) * smooth((z - base - 2.6 * k) / 1.6)
        return np.where(inside > 0, out, 0)

    pebble(-W / 2, W / 2, 0, D, 6, H, 3, mats.stone("plaster", (0.640, 0.630, 0.605), (0.560, 0.550, 0.525), 0.85), dent,
           step=1.2, segments=4, name="body")
    controls = knobs({"decay_s": (-88, 430, "s"), "mix": (88, 430, "s")}, "brass", "black", names=REVERB_NAMES)
    name("Hall reverb", 26, "black")
    return {"body": (W, H, D), "controls": controls + stand(0, 112, (104, 112))}


# --- the rest ---------------------------------------------------------------------------------------------------

def comp(on):
    """The idea: pressure. A block of soft pink clay, squeezed by a band of steel."""
    rubber(W, D)
    height = 440

    def squeeze(x, z):
        return 13 * np.exp(-((z - 228) / 34) ** 2) * smooth((118 - np.abs(x)) / 40)

    pebble(-W / 2, W / 2, 0, D, 6, height, 30, mats.felt("rose", (0.700, 0.300, 0.265)), squeeze, step=2.5, segments=12, name="body")
    band = mats.brushed("band", (0.66, 0.665, 0.67), 0.22, 0.7)
    box(-W / 2 - 2, W / 2 + 2, -2, D + 2, 214, 242, band, r=1.4, name="band")
    controls = knobs({"sustain": (-66, 344, "m"), "level_db": (66, 344, "m")}, "ivory", "black",
                     names={"sustain": "Sustain", "level_db": "Level"})
    name("Compressor", 34, "black")
    return {"body": (W, height, D), "controls": controls + stand(0, 118, (104, 118)), "shadows": 0.45}


def gate(on):
    """The idea: a door left ajar. Two black leaves with a slit of light between them."""
    rubber(W, D)
    black = mats.powder("black", (0.013, 0.013, 0.014), 0.42)
    box(-W / 2, -4, 0, D, 6, H, black, r=1.6, name="left")
    box(4, W / 2, 0, D, 6, H, black, r=1.6, name="right")
    s = mats.Shader(f"slit-{on}", (0.02, 0.012, 0.008), 0.6)
    if on:
        s.set("Emission Color", (1.0, 0.27, 0.0, 1))
        s.set("Emission Strength", 0.7)
    box(-6, 6, 26, 30, 8, H - 2, s.mat, r=0, name="light")
    controls = knobs({"threshold_db": (-76, 372, "l")}, "steel", "ivory", names={"threshold_db": "Threshold"})
    name("Gate", 32, "ivory", x=-76)
    return {"body": (W, H, D), "controls": controls + [("power", "power", "power/foot", 78, 0, 104)], "lit": (-9, 9, 2, H + 6)}


def wah(on):
    """The idea: the treadle. A ribbed tongue of rubber that leans out of a steel cradle."""
    w, height, depth = 260, 486, 170
    rubber(w, depth)
    steel = mats.brushed("cradle", (0.115, 0.118, 0.125), 0.34, 0.5)
    box(-w / 2, w / 2, 0, depth, 6, height, steel, r=2.0, name="body")
    black = mats.plain("tread", (0.022, 0.022, 0.023), 0.62)
    pieces = [prism(plate(-100, 100, 52, 326, 26), -14, 2, black, r=4, segments=5, name="tongue")]
    for k in range(15):
        z = 78 + 15.9 * k
        pieces.append(box(-82, 82, -19, -12, z - 3.8, z + 3.8, black, r=2.6, name="rib"))
    group(pieces, "treadle").rotation_euler.x = math.radians(5)      # leans towards the foot at the top
    controls = knobs({"freq_hz": (-52, 410, "l")}, "brass", "ivory", names={"freq_hz": "Frequency"})
    controls = [controls[0]]
    parts.PRINT[-1].update(text="Frequency", x=66, z=440, size=18, align="CENTER")
    name("Wah", 26, "ivory")
    controls += [("lamp", "lamp", "lamp/jewel", 38, 0, 392), ("power", "power", "power/bat", 90, 0, 384)]
    return {"body": (w, height, depth), "controls": controls}


def eq(on):
    """The idea: five lines. Aluminium, five slots, nothing else."""
    rubber(W, D)
    alu = mats.brushed("blank", (0.62, 0.625, 0.63), 0.28, 0.6)
    body = prism(plate(-W / 2, W / 2, 6, H, 4), 0, D, alu, r=2, name="body")
    travel, mid, controls = 196, 336, []
    ink = mats.ink("black")
    for k in range(5):
        x = -104 + 52 * k
        cut(body, box(x - 2.6, x + 2.6, -20, 30, mid - travel / 2 - 8, mid + travel / 2 + 8, alu, r=0, name="slot"))
        for j in range(5):
            z = mid + (j - 2) * travel / 4
            for side in (-1, 1):
                x0, x1 = sorted((x + side * 8, x + side * (17 if j == 2 else 13)))
                mark = mesh_object("mark", [(x0, -0.12, z - 0.6), (x1, -0.12, z - 0.6), (x1, -0.12, z + 0.6), (x0, -0.12, z + 0.6)],
                                   [(0, 1, 2, 3)], ink, smooth=False)
                mark.visible_shadow = mark.visible_glossy = False
        controls.append((f"gain_{k + 1}", "fader", "fader/cap", x, 0, mid))
    box(-130, 130, 28, 32, mid - travel / 2 - 10, mid + travel / 2 + 10, mats.plain("void", (0.004, 0.004, 0.004), 0.9), r=0, name="back")
    name("Equaliser", 28, "black")
    return {"body": (W, H, D), "controls": controls + stand(0, 104, (0, 190)), "travel": travel}


def pitch(on):
    """The idea: stairs. Twelve steps for the twelve semitones of an octave."""
    rubber(W, D)
    slate = mats.stone("slate", (0.060, 0.072, 0.080), (0.036, 0.044, 0.050), 0.7)
    box(-W / 2, W / 2, 62, D, 6, H, slate, r=1.6, name="back")
    n = 12
    for k in range(n):                           # the front climbs from left to right
        x0 = -W / 2 + k * W / n
        box(x0 + 0.4, x0 + W / n - 0.4, 0, 62, 6, 204 + k * 8.4, slate, r=1.0, name="step")
    controls = knobs({"semitones": (-66, 400, "l"), "mix": (78, 408, "s")}, "ivory", "ivory", 62,
                     {"semitones": "Shift", "mix": "Mix"})
    name("Pitch", 28, "ivory")
    return {"body": (W, H, D), "controls": controls + stand(0, 116, (104, 116))}


def tuner(on):
    """The idea: a dark mirror. The interface draws the reading into the glass."""
    w, height, depth = 300, 400, 120
    rubber(w, depth)
    white = mats.powder("white", (0.66, 0.67, 0.675), 0.45)
    body = prism(plate(-w / 2, w / 2, 6, height, 20), 0, depth, white, r=2.5, name="body")
    x0, x1, z0, z1 = -128, 128, 190, 376
    cut(body, prism(plate(x0 - 2, x1 + 2, z0 - 2, z1 + 2, 10), -20, 12, white, r=0, name="opening"))
    s = mats.Shader("glass", (0.010, 0.0105, 0.011), 0.25)
    s.set("Coat Weight", 0.5)
    prism(plate(x0, x1, z0, z1, 8), 2, 10, s.mat, r=1.0, name="glass")
    name("Tuner", 30, "black")
    return {"body": (w, height, depth), "controls": stand(0, 106, (104, 106)), "screen": (x0 + 10, x1 - 10, z0 + 10, z1 - 10, 2)}


OBJECTS = {
    "delay/tape": tape, "delay/analog": analog, "delay/digital": digital,
    "mod/chorus": chorus, "mod/phaser": phaser, "mod/flanger": flanger, "mod/tremolo": tremolo, "mod/vibrato": vibrato,
    "mod/vibe": vibe, "mod/rotary": rotary, "wah/wah": wah, "comp/comp": comp, "gate/gate": gate,
    "reverb/spring": spring, "reverb/plate": sheet, "reverb/room": room, "reverb/hall": hall,
    "tuner/tuner": tuner, "eq/eq": eq, "pitch/pitch": pitch,
}
