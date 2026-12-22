"""Microphones, each on its own stand, made to be placed in front of a cabinet (same scale)."""
import math

from aw import mats
from aw.geo import box, group, lathe, plate, prism

W, H, D = 170, 420, 130


def tripod(top):
    """A turned foot and a thin steel rod."""
    black = mats.powder("black", (0.013, 0.013, 0.014), 0.42)
    foot = lathe([(0, 0), (66, 0), (66, 7, 2.5), (60, 10, 3), (13, 13, 4), (11, 26, 2), (0, 26)], black, "Z", 160, "foot")
    rod = lathe([(0, 24), (4.2, 24), (4.2, top), (0, top)], mats.metal("steel", (0.62, 0.62, 0.63), 0.17), "Z", 64, "rod")
    for part in (foot, rod):
        part.location.y = D / 200
    return D / 2


def grid(name, color=(0.60, 0.605, 0.61), pitch=4.4, hole=2.9):
    return mats.perforated(name, color, pitch, hole, 0.3)


def dynamic(on):
    """The idea: a torch. A tapered barrel of blackened steel that leans into the sound."""
    y = tripod(286)
    steel = mats.metal("steel", (0.62, 0.62, 0.63), 0.17)
    body = mats.brushed("gunmetal", (0.115, 0.118, 0.125), 0.34, 0.5)
    dark = mats.plain("interior", (0.005, 0.0048, 0.0046), 0.7, 0.2)
    parts = [lathe([(0, -92), (14, -92, 2), (15, -60), (21, 34, 3), (21, 46)], body, "Z", 128, "barrel"),
             lathe([(21, 46), (25, 47, 0.8), (25, 53, 0.8), (22, 54)], steel, "Z", 128, "ring"),
             lathe([(20, 52), (20, 88), (17, 92, 3), (0, 93)], dark, "Z", 96, "core")]
    for k in range(8):                          # stacked rings instead of a basket
        z = 57 + 4.7 * k
        parts.append(lathe([(20, z), (24.5, z + 0.3, 0.8), (24.5, z + 2.6, 0.8), (20, z + 2.9)], steel, "Z", 128, "slat"))
    parts.append(lathe([(24.5, 94.5, 0), (24.5, 97.5, 1.5), (0, 99)], steel, "Z", 128, "cap"))
    parts.append(lathe([(17, -26), (24, -25, 1), (24, -7, 1), (18, -6)], mats.plain("bakelite", (0.010, 0.009, 0.009), 0.35), "Z", 96, "clip"))
    holder = group(parts, "microphone", (0, y - 16, 306))
    holder.rotation_euler = (math.radians(-18), math.radians(-38), 0)
    return {"body": (W, H, D), "controls": []}


def ribbon(on):
    """The idea: a harp. The ribbon hangs in the open between two uprights of brass."""
    y = tripod(196)
    brass = mats.brushed("tube", (0.74, 0.46, 0.17), 0.30, 0.5)
    black = mats.powder("black", (0.013, 0.013, 0.014), 0.42)
    foil = mats.brushed("foil", (0.72, 0.725, 0.73), 0.22, 0.6)
    z0, z1 = 196, 404
    prism(plate(-37, 37, z0, z0 + 40, 9), y - 22, y + 22, black, r=2, name="base")
    prism(plate(-37, 37, z1 - 26, z1, 9), y - 22, y + 22, black, r=2, name="head")
    for x in (-29, 29):
        lathe([(0, z0 + 38), (5, z0 + 38), (5, z1 - 24), (0, z1 - 24)], brass, "Z", 64, "upright").location = (x / 100, (y - 12) / 100, 0)
        lathe([(0, z0 + 38), (5, z0 + 38), (5, z1 - 24), (0, z1 - 24)], brass, "Z", 64, "upright").location = (x / 100, (y + 14) / 100, 0)
    count = 34                                   # the corrugated ribbon
    for k in range(count):
        z = z0 + 42 + (z1 - z0 - 70) * k / count
        fold = box(-8, 8, -0.4, 0.4, -2.6, 2.6, foil, r=0, name="fold")
        fold.location = (0, y / 100, (z + 2.1) / 100)
        fold.rotation_euler.x = math.radians(38 if k % 2 else -38)
    for x in (-15, 15):
        box(x - 2, x + 2, y - 9, y + 9, z0 + 38, z1 - 24, black, r=0.8, name="magnet")
    return {"body": (W, H, D), "controls": []}


def condenser(on):
    """The idea: a lantern. A white cylinder, its upper half a basket of fine steel."""
    y = tripod(190)
    white = mats.lacquer("shell", (0.60, 0.60, 0.585), 0.35, 0.6)
    steel = mats.metal("steel", (0.62, 0.62, 0.63), 0.17)
    z0, zm, z1, r = 188, 308, 408, 35
    parts = [lathe([(0, z0), (r - 9, z0, 3), (r, z0 + 11, 3), (r, zm, 1), (0, zm)], white, "Z", 160, "shell"),
             lathe([(r - 2, zm), (r + 1.5, zm + 0.5, 1), (r + 1.5, zm + 6, 1), (r - 2, zm + 6.5)], steel, "Z", 160, "ring"),
             lathe([(0, zm + 20), (3, zm + 20), (3, zm + 34), (0, zm + 34)], steel, "Z", 48, "post")]
    capsule = lathe([(0, -6), (21, -6, 1), (21, 6, 1), (18, 7), (0, 7)], mats.metal("gold", (0.80, 0.52, 0.20), 0.22), "Y", 96, "capsule")
    capsule.location.z = (zm + 52) / 100
    bars = 40
    for k in range(bars):
        a = 2 * math.pi * k / bars
        wire = lathe([(0, zm + 5), (0.95, zm + 5), (0.95, z1 - 11), (0, z1 - 11)], steel, "Z", 12, "wire")
        wire.location = ((r - 2) * math.cos(a) / 100, (r - 2) * math.sin(a) / 100, 0)
        parts.append(wire)
    for z in (zm + 34, zm + 62):
        parts.append(lathe([(r - 3.4, z), (r - 0.6, z), (r - 0.6, z + 1.8), (r - 3.4, z + 1.8)], steel, "Z", 128, "hoop"))
    parts.append(lathe([(r - 3, z1 - 12), (r + 1, z1 - 12, 0.6), (r + 1, z1 - 7, 3), (r - 10, z1, 5), (0, z1 + 1)], steel, "Z", 160, "cap"))
    group([*parts, capsule], "microphone", (0, y, 0))
    return {"body": (W, H, D), "controls": []}


OBJECTS = {"mic/dynamic": dynamic, "mic/ribbon": ribbon, "mic/condenser": condenser}
