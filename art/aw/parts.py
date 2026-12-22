"""Controls and components that several objects share.

A control part is built around the origin with the panel in the plane y = 0, facing -y.
Every builder returns the list of its objects."""
import math

import bpy

from . import mats
from .geo import box, cut, group, lathe, mesh_object
from .stage import U

SWEEP = 270                     # knob travel in degrees


def knob_ebony(d, value=0.5):
    """Turned from black aluminium: knurled wall, polished chamfer, shallow dish, ivory pointer."""
    r, h = d / 2, d * 0.40
    teeth = max(48, int(math.pi * d / 2.6))

    def knurl(angle, rr, hh):
        if rr < r - 0.8 or hh < 3.2 or hh > h - 2.0:
            return 0
        return -0.55 * (0.5 + 0.5 * math.cos(angle * teeth))

    wall = [(r - 2.2, 0), (r - 2.2, 2.4), (r, 2.8, 0.3), (r, 3.4), (r, h - 2.2), (r - 0.05, h - 1.9, 0.2)]
    body = lathe(wall, mats.anodised(), "Y", teeth * 6, "knob-wall", knurl)
    lip = lathe([(r - 0.05, h - 1.9), (r - 1.9, h, 0.35), (r - 2.7, h)], mats.metal("bright-edge", (0.17, 0.17, 0.175), 0.18),
                "Y", 256, "knob-lip")
    dish = [(r - 2.7, h)]
    for k in range(1, 25):
        t = 1 - k / 24
        dish.append(((r - 2.7) * t, h - d * 0.030 * (1 - t ** 2)))
    face = lathe(dish, mats.anodised(), "Y", 256, "knob-face")
    parts = [body, lip, face]

    parts.append(pointer(d, h, 0.030, r - 2.7, r * 0.44, r - 2.7, "ivory"))
    return turned(parts, value)


def turned(parts, value):
    holder = group(parts, "knob")
    holder.rotation_euler = (0, math.radians((value - 0.5) * SWEEP), 0)
    return parts


def pointer(d, h, sag, rim, inner, outer, color, width=0.026):
    """A line that follows the shallow dish of a knob face. `sag` is the depth of the dish in d."""
    w, verts, faces, n = max(1.5, d * width), [], [], 14
    for k in range(n + 1):
        rr = inner + (outer - inner) * k / n
        hh = h - d * sag * (1 - (rr / rim) ** 2) + 0.12
        verts += [(-w, -hh, rr), (w, -hh, rr)]
        if k:
            a = 2 * k
            faces.append((a - 2, a - 1, a + 1, a))
    return mesh_object("pointer", verts, faces, mats.ink(color))


def face_of(rim, h, sag, mat):
    """The turned face: a dish (sag > 0) or a dome (sag < 0) of the given depth."""
    steps = [k / 24 for k in range(24, -1, -1)]
    return lathe([(rim * s, h - sag * (1 - s ** 2)) for s in steps], mat, "Y", 256, "knob-face")


def knob_ivory(d, value=0.5):
    """Cast resin the colour of piano keys: a plain drum with a soft edge and a black line."""
    r, h = d / 2, d * 0.36
    s = mats.Shader("ivory", (0.66, 0.60, 0.47), 0.32)
    s.set("Coat Weight", 0.5)
    s.set("Coat Roughness", 0.12)
    s.set("Subsurface Weight", 0.12)
    s.set("Subsurface Scale", 0.03)
    soft = d * 0.055
    wall = lathe([(r - 2, 0), (r - 2, 2.2), (r, 2.8, 0.5), (r - 0.6, h, soft), (r - soft * 2.2, h)], s.mat, "Y", 256, "knob-wall")
    face = face_of(r - soft * 2.2, h, -d * 0.022, s.mat)
    line = pointer(d, h, -0.022, r - soft * 2.2, 0, r - soft * 1.4, "black", 0.022)
    return turned([wall, face, line], value)


def knob_metal(d, value, name, color, ink):
    """Turned from solid bar: a fine coin edge, a polished step and a spun face."""
    r, h = d / 2, d * 0.38
    teeth = int(math.pi * d / 1.9)

    def coin(angle, rr, hh):
        return -0.45 * (0.5 + 0.5 * math.cos(angle * teeth)) if rr > r - 0.4 and 3 < hh < h * 0.55 else 0

    spun = mats.brushed(name, tuple(c * 0.74 for c in color), 0.33, 0.9, "spun", 0.7)
    bright = mats.metal(name, color, 0.16)
    step = r - d * 0.055
    wall = [(r - 2, 0), (r - 2, 2.2), (r, 2.6, 0.3), (r, 3.4), (r, h * 0.54), (r, h * 0.62, 0.6), (step, h * 0.66, 0.6)]
    body = lathe(wall, bright, "Y", teeth * 4, "knob-wall", coin)
    top = lathe([(step, h * 0.66), (step, h - 1.6), (step - 1.7, h, 0.4), (step - 2.4, h)], bright, "Y", 256, "knob-step")
    face = face_of(step - 2.4, h, d * 0.02, spun)
    line = pointer(d, h, 0.02, step - 2.4, r * 0.40, step - 2.4, ink, 0.024)
    return turned([body, top, face, line], value)


def knob_brass(d, value=0.5):
    return knob_metal(d, value, "knob-brass", (0.76, 0.48, 0.18), "black")


def knob_steel(d, value=0.5):
    return knob_metal(d, value, "knob-steel", (0.70, 0.705, 0.71), "black")


def knob_fin(d, value=0.5):
    """A blade to grip on a flat disc, matt black, with an ivory line along its back."""
    r, h, w = d / 2, d * 0.44, d * 0.125
    black = mats.plain("phenolic", (0.016, 0.016, 0.017), 0.42)
    disc = lathe([(r - 2, 0), (r - 2, 2), (r, 2.6, 0.4), (r, 6, 1.2), (r - 4, 7.4, 1.5), (0, 7.8)], black, "Y", 256, "disc")
    blade = box(-w, w, -h, -5, -r * 0.90, r * 0.98, black, r=d * 0.045, segments=6, name="blade")
    line = mesh_object("line", [(-1.6, -h - 0.12, r * 0.30), (1.6, -h - 0.12, r * 0.30), (1.6, -h - 0.12, r * 0.88),
                                (-1.6, -h - 0.12, r * 0.88)], [(0, 1, 2, 3)], mats.ink("ivory"))
    return turned([disc, blade, line], value)


def cap(state=None):
    """Fader cap: a black aluminium block with a hollow for the finger and an ivory line."""
    dark = mats.Shader("cap", (0.10, 0.10, 0.105), 0.36, 1.0).mat
    body = box(-15, 15, -20, -2, -21, 21, dark, r=2.2, name="cap")
    hollow = lathe([(0, 0), (21, 0), (21, 60), (0, 60)], dark, "Z", 128, "hollow")
    hollow.rotation_euler = (0, math.pi / 2, 0)
    hollow.location = (-30 * U, -36 * U, 0)
    cut(body, hollow)
    line = box(-15.1, 15.1, -15.9, -14.6, -1.1, 1.1, mats.ink("ivory"), r=0, name="line")
    return [body, line]


def bat(on=None):
    """Steel toggle: a hexagonal nut and a tapered lever, up is on. The camera looks down a little,
    so the lever swings further up than down to look even. None points it straight out: that is
    what throws the shadow on the panel, which has to suit both positions."""
    steel = mats.metal("steel", (0.62, 0.62, 0.63), 0.17)
    nut = lathe([(0, 5), (14, 5, 1.0), (16, 3.2, 0.6), (16, 0)], mats.brushed("nut", mats.STEEL, 0.25, 0.5, "spun"),
                "Y", 6, "nut", fillet=2)
    nut.data.shade_flat()
    collar = lathe([(6.2, 5), (10.6, 5), (10.6, 11, 1.0), (8.6, 13, 0.8), (6.8, 13)], steel, "Y", 64, "collar")
    hole = lathe([(0, 12), (7.2, 12)], mats.plain("void", (0.004, 0.004, 0.004), 0.9), "Y", 48, "hole")
    lever = lathe([(0, 0), (3.5, 0), (3.8, 12), (6.2, 42, 2), (5.6, 48, 4), (0, 50, 4)], steel, "Y", 64, "lever")
    lever.rotation_euler = (math.radians({None: 0, True: -46, False: 24}[on]), 0, 0)
    lever.location = (0, -5 * U, 0)
    return [nut, collar, hole, lever]


def foot(pressed=False):
    """Footswitch: a wide steel button in a turned collar."""
    y = 3.5 if pressed else 0
    collar = lathe([(26.5, 0), (33, 0), (33, 5, 1.2), (30.5, 7, 0.8), (27.5, 7, 0.6), (26.5, 5.5)],
                   mats.brushed("collar", mats.STEEL, 0.24, 0.6, "spun"), "Y", 160, "collar")
    top = [(26, 0), (26, 13, 2.4)]
    top += [(26 * math.cos(t), 13 + 3.6 * math.sin(t)) for t in (math.radians(a) for a in range(24, 91, 6))]
    button = lathe(top, mats.brushed("button", (0.62, 0.62, 0.625), 0.27, 0.65, "spun"), "Y", 160, "button")
    button.location.y = y * U
    return [collar, button]


AMBER = (1.0, 0.27, 0.0)


def jewel(on=False):
    """Pilot lamp: a small amber lens in a steel ring."""
    ring = lathe([(6.4, 0), (9.6, 0), (9.6, 2.6, 0.8), (7.6, 3.8, 0.6), (6.4, 2.8)],
                 mats.metal("steel", (0.62, 0.62, 0.63), 0.17), "Y", 96, "ring")
    s = mats.Shader(f"lens-{on}", (0.14, 0.030, 0.006), 0.12)
    s.set("Coat Weight", 1.0)
    if on:
        s.set("Emission Color", (*AMBER, 1))
        s.set("Emission Strength", 1.1)
    lens = lathe([(6.6 * math.cos(t), 1.5 + 3.4 * math.sin(t)) for t in (math.radians(a) for a in range(0, 91, 6))],
                 s.mat, "Y", 96, "lens")
    return [ring, lens]


def valve(x, y, z, r, h, on, name="valve"):
    """A glass valve on its socket: base, plates between two mica discs, getter mirror, heater."""
    parts = []
    base_h = h * 0.16
    black = mats.plain("bakelite", (0.010, 0.009, 0.009), 0.35)
    parts.append(lathe([(0, 0), (r * 1.22, 0), (r * 1.22, 2.4, 0.6), (r * 1.06, 3.2, 0.4), (r * 1.06, base_h, 1.2),
                        (r * 0.9, base_h)], black, "Z", 96, name + "-base"))
    glass = [(r * 0.97, base_h - 1), (r, base_h + r * 0.25, r * 0.2), (r, h - r * 0.72)]
    glass += [(r * math.cos(t), h - r * 0.72 + r * 0.62 * math.sin(t)) for t in
              (math.radians(a) for a in range(8, 78, 7))]
    glass += [(r * 0.13, h - r * 0.09, 0.6), (r * 0.10, h + r * 0.10, 0.8), (0, h + r * 0.14)]
    parts.append(lathe(glass, mats.clear("bulb", (0.985, 0.985, 0.98), 2.6), "Z", 128, name + "-glass"))

    # The getter: a silver mirror that fades out down the inside of the dome.
    s = mats.Shader("getter", (0.62, 0.61, 0.60), 0.10, 1.0)
    high = s.node("ShaderNodeSeparateXYZ", {0: s.node("ShaderNodeTexCoord").outputs["Object"]}).outputs["Z"]
    s.set("Alpha", s.span(high, (h - r * 1.25) * U, (h - r * 0.55) * U, 0.0, 0.97, True))
    q = r * 0.965
    mirror = [(q, h - r * 1.3), (q, h - r * 0.72)]
    mirror += [(q * math.cos(t), h - r * 0.75 + q * 0.62 * math.sin(t)) for t in
               (math.radians(a) for a in range(8, 90, 7))]
    parts.append(lathe(mirror, s.mat, "Z", 96, name + "-getter"))

    lo, hi = base_h + h * 0.09, h - r * 1.42
    mica = mats.plain("mica", (0.55, 0.52, 0.46), 0.4)
    for level in (lo - 1.6, hi + 1.6):
        parts.append(lathe([(0, level - 0.5), (r * 0.86, level - 0.5), (r * 0.86, level + 0.5), (0, level + 0.5)],
                           mica, "Z", 24, name + "-mica", fillet=1))
    plate = mats.Shader("plate", (0.055, 0.056, 0.06), 0.42, 0.8).mat
    w, d = r * 0.60, r * 0.40
    parts.append(box(-w, w, -d, d, lo, hi, plate, r=min(3.0, d * 0.5), name=name + "-plate"))
    for side in (-1, 1):                               # cooling fins and the crimped ribs
        parts.append(box(side * w - 0.6, side * w + side * r * 0.22 + 0.6, -0.7, 0.7, lo + 2, hi - 2, plate, r=0.3,
                         name=name + "-fin")) if side > 0 else parts.append(
            box(-w - r * 0.22 - 0.6, -w + 0.6, -0.7, 0.7, lo + 2, hi - 2, plate, r=0.3, name=name + "-fin"))
    for k in (0.28, 0.72):
        zc = lo + (hi - lo) * k
        parts.append(box(-w - 0.4, w + 0.4, -d - 0.9, d + 0.9, zc - 1.1, zc + 1.1, plate, r=0.6, name=name + "-rib"))
    if on:
        hot = mats.glow((1.0, 0.25, 0.0), 4.5)
        warm = mats.glow((1.0, 0.20, 0.0), 1.0)
    else:
        hot = warm = mats.plain("heater", (0.10, 0.09, 0.08), 0.5)
    for side in (-0.26, 0.26):
        parts.append(lathe([(0, hi), (r * 0.09, hi), (r * 0.09, hi + 5.2, 0.8), (0, hi + 5.4)], hot, "Z", 24, name + "-heater"))
        parts[-1].location.x = side * r * U
        parts.append(lathe([(0, lo - 5.0), (r * 0.08, lo - 5.0), (r * 0.08, lo), (0, lo)], hot, "Z", 24, name + "-heater"))
        parts[-1].location.x = side * r * U
    # The slot in the plate through which the cathode shows.
    parts.append(box(-0.9, 0.9, -d - 0.15, -d + 0.2, lo + 5, hi - 5, warm, r=0, name=name + "-slot"))
    # `location` of children is relative to the holder.
    group(parts, name, (x, y, z))
    return parts


PRINT = []                      # lettering of the object being built, see label()


def label(words, x, z, y=0, size=20, color="ivory", align="CENTER"):
    """Lettering in the plane y, `size` is the em height and z the baseline.

    It is not modelled: build.py prints it on the finished close-up with the same typeface. That
    keeps small type crisp, and leaves it out of the room view, where it would be too small to read."""
    PRINT.append(dict(text=words, x=x, y=y, z=z, size=size, color=color, align=align))


def ticks(x, z, d, y=-0.12, color="ivory", count=11, gap=6.5, length=4.0, width=1.0):
    """Fine marks around a knob, from minimum to maximum."""
    verts, faces = [], []
    for k in range(count):
        a = math.radians((k / (count - 1) - 0.5) * SWEEP)
        r0 = d / 2 + gap
        r1 = r0 + length * (1.0 if k in (0, (count - 1) / 2, count - 1) else 0.55)
        s, c = math.sin(a), math.cos(a)
        n = len(verts)
        for rr, side in ((r0, -1), (r0, 1), (r1, 1), (r1, -1)):
            verts.append((x + s * rr + c * side * width / 2, y, z + c * rr - s * side * width / 2))
        faces.append((n, n + 1, n + 2, n + 3))
    obj = mesh_object("ticks", verts, faces, mats.ink(color), smooth=False)
    obj.visible_shadow = obj.visible_glossy = False
    return obj


STYLES = {"ebony": knob_ebony, "ivory": knob_ivory, "brass": knob_brass, "steel": knob_steel, "fin": knob_fin}
SIZES = {"s": 60, "m": 82, "l": 124}
KNOBS = {f"knob/{style}-{size}": (build, d) for style, build in STYLES.items() for size, d in SIZES.items()}
STATIC = {"power/bat": bat, "power/foot": foot, "lamp/jewel": jewel, "fader/cap": cap}


def control_part(sprite, state=None):
    """Builds the part behind a sprite id: a knob at 0..1, a switch or lamp at False/True."""
    if sprite in KNOBS:
        build, d = KNOBS[sprite]
        return build(d, 0.5 if state is None else state)
    return STATIC[sprite](state) if state is not None else STATIC[sprite]()


def move(parts, x, y, z):
    """Shifts a control part to its place on a panel (parts may already sit in a group)."""
    roots = {p.parent or p for p in parts}
    for root in roots:
        root.location = (root.location.x + x * U, root.location.y + y * U, root.location.z + z * U)
    bpy.context.view_layer.update()
