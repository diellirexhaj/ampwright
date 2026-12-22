"""Loudspeaker cabinets. All of them are 660 wide, the width of an amplifier on top of them."""
import math

import numpy as np

from aw import mats
from aw.geo import box, cut, frame, lathe, mesh_object, plate, prism

W, FOOT = 660, 7


def canvas(x0, x1, z0, z1, y, mat, discs=(), shape=None, push=9.0, shoulder=16.0, step=2.0):
    """Cloth stretched over a frame. Discs (x, z, radius) press it forward from behind, or pull it
    back with a negative push. `shape` is the same as a distance function, negative inside."""
    xs, zs = np.linspace(x0, x1, int((x1 - x0) / step) + 1), np.linspace(z0, z1, int((z1 - z0) / step) + 1)
    gx, gz = np.meshgrid(xs, zs)
    lift = np.zeros_like(gx)
    away = [np.hypot(gx - x, gz - z) - r for x, z, r in discs] + ([shape(gx, gz)] if shape else [])
    for d in away:
        t = np.clip((shoulder - d) / shoulder, 0, 1)
        # A crisp rim that relaxes into the flat cloth: taut fabric over a hoop.
        lift = np.maximum(lift, 0.35 * t * t * (3 - 2 * t) + 0.65 * t ** 2.6)
    w = len(xs)
    verts = np.stack([gx, y - push * lift, gz], -1).reshape(-1, 3)
    i = np.arange(w * len(zs)).reshape(len(zs), w)
    faces = np.stack([i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]], -1).reshape(-1, 4)
    obj = mesh_object("cloth", verts.tolist(), faces.tolist(), mat)
    uv = obj.data.uv_layers.new(name="UVMap")
    flat = np.stack([(gx - x0) / (x1 - x0), (gz - z0) / (z1 - z0)], -1).reshape(-1, 2)
    uv.data.foreach_set("uv", flat[faces.ravel()].astype(np.float32).ravel())
    return obj


def dark():
    return mats.plain("interior", (0.005, 0.0048, 0.0046), 0.7, 0.2)


def case(height, depth, t, mat, r=1.5):
    """Base, frame and a dark back. Returns the opening: half width, bottom, top."""
    box(-W / 2 + 12, W / 2 - 12, 10, depth - 10, 0, FOOT + 1, dark(), r=1, name="foot")
    frame(W, FOOT, height, depth, t, mat, r=r)
    inner, bottom, top = W / 2 - t, FOOT + t, height - t
    box(-inner, inner, 34, 38, bottom, top, dark(), r=0, name="back")
    return inner, bottom, top


def cover(name, inner, bottom, top, warp, weft, seed, pitch=3, **shape):
    wool = mats.cloth(name, 2 * inner - 3, top - bottom - 3, pitch, warp, weft, seed)
    return canvas(-inner + 1.5, inner - 1.5, bottom + 1.5, top - 1.5, 18, wool, **shape)


def done(height, depth):
    """`stand` is where the front edge of an amplifier meets the top: a little behind the front."""
    return {"body": (W, height, depth), "controls": [], "stand": (12, height)}


def green_4x12(on):
    """The idea: a shaped canvas. Four discs press against bottle-green wool from behind."""
    height, depth = 606, 262
    inner, bottom, top = case(height, depth, 17, mats.ash("black"))
    mid = (bottom + top) / 2
    discs = [(sx * 139, mid + sz * 139, 110) for sx in (-1, 1) for sz in (-1, 1)]
    cover("green", inner, bottom, top, ((0.012, 0.050, 0.030), (0.040, 0.120, 0.070)),
          ((0.010, 0.036, 0.024), (0.075, 0.150, 0.085)), 11, discs=discs, push=11)
    return done(height, depth)


def v30_4x12(on):
    """The idea: four panels of charcoal felt, a cross of steel between them, a bowl sunk into each."""
    height, depth, t = 606, 262, 11
    steel = mats.powder("black", (0.013, 0.013, 0.014), 0.42)
    inner, bottom, top = case(height, depth, t, steel, 2.0)
    mid, bar = (bottom + top) / 2, 5
    side_x, side_z = (inner - bar - 4) / 2, (top - mid - bar - 4) / 2
    wool = ((0.020, 0.021, 0.023), (0.060, 0.062, 0.066))
    cloth = mats.cloth("charcoal", 2 * side_x, 2 * side_z, 3, wool, ((0.013, 0.013, 0.015), (0.105, 0.105, 0.108)), 21)
    for sx in (-1, 1):
        for sz in (-1, 1):
            cx, cz = sx * (bar + 2 + side_x), mid + sz * (bar + 2 + side_z)
            canvas(cx - side_x, cx + side_x, cz - side_z, cz + side_z, 13, cloth, discs=[(cx, cz, 96)], push=-14, shoulder=22)
    raw = mats.brushed("cross", (0.60, 0.605, 0.61), 0.24, 0.6)
    box(-inner, inner, 4, 20, mid - bar, mid + bar, raw, r=1.0, name="bar")
    post = box(-(top - bottom) / 2, (top - bottom) / 2, 4.4, 20, -bar, bar, raw, r=1.0, name="post")
    post.rotation_euler = (0, math.pi / 2, 0)
    post.location = (0, post.location.y, mid / 100)
    return done(height, depth)


LINEN = (((0.30, 0.31, 0.32), (0.56, 0.57, 0.58)), ((0.24, 0.26, 0.28), (0.62, 0.62, 0.61)))


def us_1x12(on):
    """The idea: one full moon in silver linen."""
    height, depth = 470, 262
    inner, bottom, top = case(height, depth, 9, mats.brushed("frame", (0.66, 0.665, 0.67), 0.26, 0.6), 1.4)
    cover("linen", inner, bottom, top, *LINEN, 5, discs=[(0, (bottom + top) / 2, 158)], push=15, shoulder=20)
    return done(height, depth)


def us_2x12(on):
    """The idea: the same linen, two discs that touch."""
    height, depth = 440, 262
    inner, bottom, top = case(height, depth, 9, mats.brushed("frame", (0.66, 0.665, 0.67), 0.26, 0.6), 1.4)
    mid = (bottom + top) / 2
    cover("linen", inner, bottom, top, *LINEN, 6, discs=[(-134, mid, 122), (134, mid, 122)], push=12)
    return done(height, depth)


def blue_2x12(on):
    """The idea: walnut and indigo, the discs set on the diagonal like sun and moon."""
    height, depth = 560, 262
    inner, bottom, top = case(height, depth, 18, mats.ash("walnut"), 2.4)
    mid = (bottom + top) / 2
    cover("indigo", inner, bottom, top, ((0.010, 0.022, 0.075), (0.028, 0.060, 0.170)),
          ((0.008, 0.015, 0.052), (0.060, 0.105, 0.230)), 31, discs=[(-142, mid + 92, 118), (142, mid - 92, 118)], push=12)
    return done(height, depth)


def solid_2x12(on):
    """The idea: no cloth at all. White steel, two round fields of holes."""
    height, depth = 440, 262
    box(-W / 2 + 12, W / 2 - 12, 10, depth - 10, 0, FOOT + 1, dark(), r=1, name="foot")
    white = mats.powder("white", (0.66, 0.67, 0.675), 0.45)
    z0, mid = FOOT, (FOOT + height) / 2
    body = prism(plate(-W / 2, W / 2, z0, height, 14), 0, depth, white, r=2.5, name="body")
    discs = [(-152, mid, 134), (152, mid, 134)]
    for x, z, r in discs:
        hole = lathe([(0, -40), (r + 7, -40), (r + 7, 20), (0, 20)], white, "Y", 200, "opening")
        hole.location = (x / 100, 0, z / 100)
        cut(body, hole)
        sheet = mats.perforated(f"disc{x}", (0.66, 0.67, 0.675), 13, 7.8, 0.45, 0.0)
        disc = lathe([(r + 6, 0), (0, 0.01)], sheet, "Y", 128, "sheet")
        disc.location = (x / 100, 0.06, z / 100)
        back = lathe([(r + 6, 0), (0, 0.01)], dark(), "Y", 64, "back")
        back.location = (x / 100, 0.28, z / 100)
    return done(height, depth)


def tweed_4x10(on):
    """The idea: a tray of four loaves. Straw cloth over small, high discs in pale ash."""
    height, depth = 560, 262
    inner, bottom, top = case(height, depth, 24, mats.ash("pale"), 5)
    mid = (bottom + top) / 2
    discs = [(sx * 140, mid + sz * 118, 88) for sx in (-1, 1) for sz in (-1, 1)]
    cover("straw", inner, bottom, top, ((0.30, 0.17, 0.062), (0.56, 0.39, 0.18)),
          ((0.22, 0.11, 0.040), (0.62, 0.45, 0.24)), 8, pitch=4, discs=discs, push=20, shoulder=26)
    return done(height, depth)


def acoustic_body(on):
    """The idea: only the soundboard. Pale spruce, one round opening with a dark ring around it."""
    height, depth, r = 500, 220, 96
    box(-W / 2 + 60, W / 2 - 60, 10, depth - 10, 0, FOOT + 1, dark(), r=1, name="foot")
    outline = plate(-W / 2, W / 2, FOOT, height, 70, 32)
    body = prism(outline, 6, depth, mats.ash("walnut"), r=3, name="sides")
    board = prism(plate(-W / 2 + 5, W / 2 - 5, FOOT + 5, height - 5, 65, 32), 0, 7, mats.ash("spruce"), r=2.0, name="board")
    mid = (FOOT + height) / 2
    for target in (body, board):
        hole = lathe([(0, -150), (r, -150), (r, 20), (0, 20)], dark(), "Y", 200, "hole")
        hole.location = (0, 0, mid / 100)
        cut(target, hole)
    for a, b, tone in ((104, 109, "black"), (112, 121, "walnut"), (124, 129, "black")):
        ring = lathe([(a, -1), (a, 0.25), (b, 0.25), (b, -1)], mats.ash(tone), "Y", 200, "rosette")
        ring.location = (0, 0, mid / 100)
    box(-r - 6, r + 6, 145, 148, mid - r - 6, mid + r + 6, dark(), r=0, name="back")
    return done(height, depth)


def none(on):
    """No loudspeaker: the white block an amplifier stands on instead."""
    height, depth = 440, 262
    box(-W / 2 + 12, W / 2 - 12, 10, depth - 10, 0, FOOT + 1, dark(), r=1, name="foot")
    box(-W / 2, W / 2, 0, depth, FOOT, height, mats.powder("plinth", (0.74, 0.742, 0.744), 0.6), r=1.2, name="block")
    return done(height, depth)


OBJECTS = {"cab/4x12-green": green_4x12, "cab/4x12-v30": v30_4x12, "cab/1x12-us": us_1x12, "cab/2x12-us": us_2x12,
           "cab/2x12-blue": blue_2x12, "cab/2x12-solid": solid_2x12, "cab/4x10-tweed": tweed_4x10,
           "cab/acoustic-body": acoustic_body, "cab/none": none}
